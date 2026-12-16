//! Linux: dpkg, rpm, pacman, Flatpak, Snap, menu entries and processes.

use std::collections::HashSet;
use std::sync::LazyLock;

use regex::Regex;

use super::unix::{
    is_executable, is_library, is_system_path_dir, lower_set, process_evidence, read_unix_processes,
};
use super::{Ent, Root, Source, home, lines, read_dir, run, walk};
use crate::model::Evidence;
use crate::pathutil;

/// The folders to scan.
pub fn roots() -> Vec<Root> {
    let h = home();
    let xdg = |var: &str, default: &str| {
        std::env::var(var).ok().filter(|v| !v.is_empty()).unwrap_or_else(|| pathutil::join(&h, default))
    };
    vec![
        Root::new("/opt", "/opt").programs(),
        Root::new(pathutil::join(&h, ".local/opt"), "~/.local/opt").programs(),
        Root::new(&h, "Profile").dot_only(),
        Root::new(xdg("XDG_CONFIG_HOME", ".config"), "~/.config"),
        Root::new(xdg("XDG_DATA_HOME", ".local/share"), "~/.local/share"),
        Root::new(pathutil::join(&h, ".local/state"), "~/.local/state"),
        Root::new(xdg("XDG_CACHE_HOME", ".cache"), "~/.cache"),
        Root::new(pathutil::join(&h, ".var/app"), "Flatpak (data)"),
    ]
}

static BUILTIN_IGNORE: LazyLock<HashSet<String>> = LazyLock::new(|| {
    lower_set(&[
        // profile
        ".cache",
        ".config",
        ".local",
        ".var",
        ".ssh",
        ".gnupg",
        ".pki",
        ".dbus",
        ".mozilla-certs",
        ".Trash",
        ".Trash-1000",
        ".themes",
        ".icons",
        ".fonts",
        ".xsession-errors",
        // ~/.config and ~/.local/share
        "autostart",
        "systemd",
        "dconf",
        "fontconfig",
        "fonts",
        "gtk-2.0",
        "gtk-3.0",
        "gtk-4.0",
        "ibus",
        "pulse",
        "pipewire",
        "wireplumber",
        "menus",
        "applications",
        "icons",
        "themes",
        "keyrings",
        "gvfs-metadata",
        "Trash",
        "mime",
        "sounds",
        "desktop-directories",
        "session",
        "gnome-shell",
        "gnome-session",
        "nautilus",
        "xdg-desktop-portal",
        "user-dirs.locale",
        "evolution",
        "tracker",
        "tracker3",
        "recently-used",
        "flatpak",
        "containers",
        "environment.d",
        "kdedefaults",
        "plasma-workspace",
        "kwinrc",
        "akonadi",
        "baloo",
        "kactivitymanagerd",
        "mesa_shader_cache",
        "mesa_shader_cache_db",
        "thumbnails",
        "gstreamer-1.0",
        "gnome-software",
        "gnome-settings-daemon",
        "goa-1.0",
        "update-notifier",
        "ubuntu-advantage",
        "packagekit",
        "snap",
        "pki",
        "dbus-1",
    ])
});

/// System folders that are never listed.
pub fn is_system_folder(name: &str, _area: &str) -> bool {
    BUILTIN_IGNORE.contains(&name.to_lowercase())
}

/// The sources of installed programs.
pub fn sources() -> Vec<Source> {
    vec![
        Source { label: "dpkg", read: read_dpkg },
        Source { label: "rpm", read: read_rpm },
        Source { label: "pacman", read: read_pacman },
        Source { label: "Flatpak", read: read_flatpak },
        Source { label: "Snap", read: read_snap },
        Source { label: "menu", read: read_desktop_entries },
        Source { label: "processes", read: read_processes },
    ]
}

fn read_dpkg() -> Vec<Evidence> {
    let Ok(text) = std::fs::read_to_string("/var/lib/dpkg/status") else { return Vec::new() };
    let mut out = Vec::new();
    let (mut name, mut installed) = (String::new(), false);
    for l in text.lines().chain(std::iter::once("")) {
        if l.is_empty() {
            if !name.is_empty() && installed {
                out.push(Evidence::new(std::mem::take(&mut name), "dpkg"));
            }
            name.clear();
            installed = false;
        } else if let Some(n) = l.strip_prefix("Package: ") {
            name = n.into();
        } else if l.starts_with("Status: ") {
            installed = l.ends_with(" installed");
        }
    }
    out
}

fn read_rpm() -> Vec<Evidence> {
    lines(&run("rpm", &["-qa", "--qf", "%{NAME}|%{VENDOR}\n"]))
        .into_iter()
        .map(|l| {
            let (name, vendor) = l.split_once('|').unwrap_or((&l, ""));
            let vendor = if vendor == "(none)" { "" } else { vendor };
            Evidence::new(name, "rpm").publisher(vendor)
        })
        .collect()
}

fn read_pacman() -> Vec<Evidence> {
    static VERSION: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"-[^-]+-[^-]+$").unwrap());
    read_dir("/var/lib/pacman/local")
        .iter()
        .filter(|e| e.is_dir())
        .map(|e| Evidence::new(VERSION.replace(&e.name, ""), "pacman"))
        .collect()
}

fn read_flatpak() -> Vec<Evidence> {
    let mut out = Vec::new();
    for l in lines(&run("flatpak", &["list", "--app", "--columns=application,name"])) {
        let parts: Vec<&str> = l.split('\t').collect();
        out.push(Evidence::new(parts[0], "Flatpak"));
        if let Some(name) = parts.get(1).filter(|n| !n.is_empty()) {
            out.push(Evidence::new(*name, "Flatpak"));
        }
        // "com.spotify.Client" is also "Client"
        if let Some(i) = parts[0].rfind('.') {
            out.push(Evidence::new(&parts[0][i + 1..], "Flatpak").exact_only());
        }
    }
    out
}

fn read_snap() -> Vec<Evidence> {
    let mut out = Vec::new();
    for l in lines(&run("snap", &["list"])).iter().skip(1) {
        let f: Vec<&str> = l.split_whitespace().collect();
        if let Some(name) = f.first() {
            let publisher = f.get(4).map_or("", |p| p.trim_end_matches('✓'));
            out.push(Evidence::new(*name, "Snap").publisher(publisher));
        }
    }
    out
}

fn read_desktop_entries() -> Vec<Evidence> {
    let h = home();
    let dirs = [
        "/usr/share/applications".to_string(),
        "/usr/local/share/applications".into(),
        "/var/lib/flatpak/exports/share/applications".into(),
        "/var/lib/snapd/desktop/applications".into(),
        pathutil::join(&h, ".local/share/applications"),
        pathutil::join(&h, ".local/share/flatpak/exports/share/applications"),
    ];
    let mut out = Vec::new();
    for d in dirs {
        walk(&d, &mut |e, _| {
            if !e.is_dir()
                && let Some(stem) = e.name.strip_suffix(".desktop")
            {
                out.push(Evidence::new(stem, "menu"));
                if let Some(name) = desktop_name(&e.path) {
                    out.push(Evidence::new(name, "menu"));
                }
            }
            true
        });
    }
    out
}

fn desktop_name(file: &str) -> Option<String> {
    let text = std::fs::read_to_string(file).ok()?;
    text.lines().find_map(|l| l.strip_prefix("Name=")).map(str::to_string)
}

fn read_processes() -> Vec<Evidence> {
    let entries = read_dir("/proc");
    if entries.is_empty() {
        return read_unix_processes(&["-eo", "comm="]);
    }
    let mut seen = HashSet::new();
    let mut out = Vec::new();
    for e in entries {
        if !e.is_dir() || !e.name.bytes().all(|b| b.is_ascii_digit()) {
            continue;
        }
        let Ok(exe) = std::fs::read_link(pathutil::join(&e.path, "exe")) else { continue };
        let exe = exe.to_string_lossy().into_owned();
        if is_system_path_dir(&pathutil::dir(&exe)) || !seen.insert(exe.clone()) {
            continue;
        }
        out.push(process_evidence(exe.strip_suffix(" (deleted)").unwrap_or(&exe)));
    }
    out
}

/// An executable of a program, not an installer, an updater or a library.
pub fn app_program(e: &Ent) -> bool {
    is_executable(e) && !super::NOT_APP_EXE.is_match(&e.name) && !is_library(&e.name)
}
