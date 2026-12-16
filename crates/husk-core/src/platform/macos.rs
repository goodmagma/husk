//! macOS: application bundles, pkgutil, Homebrew and processes.

use std::collections::HashSet;
use std::sync::LazyLock;

use regex::Regex;

use super::unix::{is_executable, is_library, lower_set, read_unix_processes};
use super::{Ent, Root, Source, home, lines, run, walk};
use crate::model::Evidence;
use crate::pathutil;

/// The folders to scan.
pub fn roots() -> Vec<Root> {
    let h = home();
    let lib = pathutil::join(&h, "Library");
    vec![
        Root::new("/Applications", "/Applications").programs(),
        Root::new(pathutil::join(&h, "Applications"), "~/Applications").programs(),
        Root::new("/Library/Application Support", "/Library/Application Support"),
        Root::new(pathutil::join(&lib, "Application Support"), "~/Library/Application Support"),
        Root::new(pathutil::join(&lib, "Caches"), "~/Library/Caches"),
        Root::new(pathutil::join(&lib, "Logs"), "~/Library/Logs"),
        Root::new(pathutil::join(&lib, "Preferences"), "~/Library/Preferences"),
        Root::new(pathutil::join(&lib, "Containers"), "~/Library/Containers"),
        Root::new(pathutil::join(&lib, "Group Containers"), "~/Library/Group Containers"),
        Root::new(&h, "Profile").dot_only(),
        Root::new(pathutil::join(&h, ".config"), "~/.config"),
        Root::new(pathutil::join(&h, ".local/share"), "~/.local/share"),
        Root::new(pathutil::join(&h, ".cache"), "~/.cache"),
    ]
}

static BUILTIN_IGNORE: LazyLock<HashSet<String>> = LazyLock::new(|| {
    lower_set(&[
        ".cache",
        ".config",
        ".local",
        ".ssh",
        ".Trash",
        ".CFUserTextEncoding",
        ".zsh_sessions",
        "Apple",
        "CloudDocs",
        "CrashReporter",
        "Knowledge",
        "AddressBook",
        "CallHistoryDB",
        "CallHistoryTransactions",
        "FileProvider",
        "iCloud",
        "Mobile Documents",
        "SyncedPreferences",
        "Keychains",
        "Metadata",
        "DifferentialPrivacy",
        "AppleMediaServices",
        "Safari",
        "Mail",
        "Messages",
        "FaceTime",
        "Photos",
        "Music",
        "TV",
        "News",
        "Stocks",
        "Weather",
        "Maps",
        "Dock",
        "Accounts",
        "Animoji",
        "Assistant",
        "Siri",
        "Spotlight",
        "icdd",
        "networkserviceproxy",
        "familycircled",
        "identityservicesd",
        "ByHost",
        "Utilities",
        "Xcode.app",
    ])
});

/// System folders that are never listed; `.app` bundles are installed programs, not leftovers.
pub fn is_system_folder(name: &str, _area: &str) -> bool {
    let n = name.to_lowercase();
    BUILTIN_IGNORE.contains(&n)
        || n.starts_with("com.apple.")
        || n.starts_with("group.com.apple.")
        || n.ends_with(".app")
}

/// The sources of installed programs.
pub fn sources() -> Vec<Source> {
    vec![
        Source { label: "Applications", read: read_applications },
        Source { label: "pkgutil", read: read_pkgutil },
        Source { label: "Homebrew", read: read_homebrew },
        Source { label: "processes", read: || read_unix_processes(&["-axo", "comm="]) },
    ]
}

fn read_applications() -> Vec<Evidence> {
    let mut out = Vec::new();
    let dirs =
        ["/Applications".to_string(), "/System/Applications".into(), pathutil::join(&home(), "Applications")];
    for d in dirs {
        walk(&d, &mut |e, depth| {
            if !e.is_dir() {
                return false;
            }
            if let Some(name) = e.name.strip_suffix(".app") {
                out.push(Evidence::new(name, "Applications").location(&e.path));
                if let Some(id) = read_bundle_id(&pathutil::join(&e.path, "Contents/Info.plist")) {
                    out.push(Evidence::new(id, "Applications").exact_only());
                }
                return false;
            }
            depth < 3
        });
    }
    out
}

fn read_bundle_id(plist: &str) -> Option<String> {
    static BUNDLE_ID: LazyLock<Regex> =
        LazyLock::new(|| Regex::new(r"<key>CFBundleIdentifier</key>\s*<string>([^<]+)</string>").unwrap());
    let data = std::fs::read(plist).ok()?;
    let text = if data.starts_with(b"<?xml") {
        String::from_utf8_lossy(&data).into_owned()
    } else {
        // binary plist
        run("plutil", &["-convert", "xml1", "-o", "-", plist])
    };
    BUNDLE_ID.captures(&text).map(|c| c[1].to_string())
}

fn read_pkgutil() -> Vec<Evidence> {
    let mut out = Vec::new();
    for id in lines(&run("pkgutil", &["--pkgs"])) {
        if id.starts_with("com.apple.") {
            continue;
        }
        out.push(Evidence::new(&id, "pkgutil").exact_only());
        // com.vendor.product: product, by vendor
        let parts: Vec<&str> = id.split('.').collect();
        if parts.len() >= 3 {
            out.push(Evidence::new(parts[2], "pkgutil").publisher(parts[1]));
        }
    }
    out
}

fn read_homebrew() -> Vec<Evidence> {
    let mut out = Vec::new();
    for kind in ["formula", "cask"] {
        for name in lines(&run("brew", &["list", &format!("--{kind}"), "-1"])) {
            out.push(Evidence::new(name, format!("Homebrew {kind}")));
        }
    }
    out
}

/// An application bundle, or an executable that is not an installer, an updater or a library.
pub fn app_program(e: &Ent) -> bool {
    if e.is_dir() {
        return e.name.ends_with(".app");
    }
    is_executable(e) && !super::NOT_APP_EXE.is_match(&e.name) && !is_library(&e.name)
}
