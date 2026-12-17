//! Windows: registry, Start menu, Store apps, processes and drivers.

use std::collections::HashSet;
use std::fs::Metadata;
use std::os::windows::fs::MetadataExt;
use std::sync::LazyLock;

use regex::Regex;
use winreg::RegKey;
use winreg::enums::{
    HKEY_CURRENT_USER, HKEY_LOCAL_MACHINE, KEY_QUERY_VALUE, KEY_READ, KEY_WOW64_32KEY, KEY_WOW64_64KEY,
};
use winreg::types::FromRegValue;

use super::{Ent, EnvVar, Root, Source, home, lines, run, walk};
use crate::model::Evidence;
use crate::pathutil;

const UNINSTALL_KEY: &str = r"SOFTWARE\Microsoft\Windows\CurrentVersion\Uninstall";

fn env(name: &str) -> String {
    std::env::var(name).unwrap_or_default()
}

/// The folders to scan.
pub fn roots() -> Vec<Root> {
    let mut profile = env("USERPROFILE");
    if profile.is_empty() {
        profile = home();
    }
    let mut roaming = env("APPDATA");
    if roaming.is_empty() {
        roaming = pathutil::join(&profile, r"AppData\Roaming");
    }
    let mut local = env("LOCALAPPDATA");
    if local.is_empty() {
        local = pathutil::join(&profile, r"AppData\Local");
    }
    let mut pf = env("ProgramW6432");
    if pf.is_empty() {
        pf = env("ProgramFiles");
    }
    vec![
        Root::new(pf, "Program Files").programs(),
        Root::new(env("ProgramFiles(x86)"), "Program Files (x86)").programs(),
        Root::new(env("ProgramData"), "ProgramData"),
        Root::new(roaming, r"AppData\Roaming"),
        Root::new(&local, r"AppData\Local"),
        Root::new(pathutil::join(&local, "Programs"), r"AppData\Local\Programs").programs(),
        Root::new(pathutil::join(&profile, r"AppData\LocalLow"), r"AppData\LocalLow"),
        Root::new(&profile, "Profile"),
        Root::new(pathutil::join(&profile, ".cache"), r"Profile\.cache"),
        Root::new(pathutil::join(&profile, ".config"), r"Profile\.config"),
        Root::new(pathutil::join(&profile, r".local\share"), r"Profile\.local\share"),
    ]
}

static BUILTIN_IGNORE: LazyLock<HashSet<String>> = LazyLock::new(|| {
    [
        // User profile
        "AppData",
        "Desktop",
        "Documents",
        "Downloads",
        "Music",
        "Pictures",
        "Videos",
        "Favorites",
        "Links",
        "Contacts",
        "Searches",
        "Saved Games",
        "3D Objects",
        "OneDrive",
        "MicrosoftEdgeBackups",
        ".cache",
        ".config",
        ".local",
        "Application Data",
        "Cookies",
        "Local Settings",
        "My Documents",
        "NetHood",
        "PrintHood",
        "Recent",
        "SendTo",
        "Start Menu",
        "Templates",
        // AppData
        "Microsoft",
        "Packages",
        "Temp",
        "Programs",
        "CrashDumps",
        "D3DSCache",
        "ConnectedDevicesPlatform",
        "Comms",
        "PeerDistRepub",
        "Publishers",
        "Common",
        "VirtualStore",
        "PlaceholderTileLogoFolder",
        "History",
        "Microsoft_Corporation",
        "IsolatedStorage",
        "Windows Master Store",
        "speech",
        "SquirrelTemp", // temporary folder of Electron installers (Squirrel)
        // Program Files / ProgramData
        "Common Files",
        "Internet Explorer",
        "Reference Assemblies",
        "MSBuild",
        "dotnet",
        "Uninstall Information",
        "Microsoft.NET",
        "PackageManagement",
        "Microsoft Update Health Tools",
        "Package Cache",
        "USOShared",
        "USOPrivate",
        "ssh",
        "regid.1991-06.com.microsoft",
        "ModifiableWindowsApps",
        "Documents and Settings",
        "SoftwareDistribution",
        "Whesvc",
        "boost_interprocess",                     // shared memory of the Boost library
        "InstallShield Installation Information", // uninstall data of InstallShield programs
    ]
    .iter()
    .map(|s| s.to_lowercase())
    .collect()
});

/// System folders that are never listed.
pub fn is_system_folder(name: &str, area: &str) -> bool {
    let n = name.to_lowercase();
    BUILTIN_IGNORE.contains(&n) || (area.starts_with("Program") && n.starts_with("windows"))
}

/// System files of the profile folder that are never listed.
pub fn is_system_file(name: &str) -> bool {
    let n = name.to_lowercase();
    n.starts_with("ntuser.") || n == "desktop.ini" || n == "thumbs.db"
}

/// The sources of installed programs.
pub fn sources() -> Vec<Source> {
    vec![
        Source { label: "registry", read: read_registry },
        Source { label: "Start menu", read: read_start_menu },
        Source { label: "Store", read: read_store_apps },
        Source { label: "processes", read: read_processes },
        Source { label: "drivers", read: read_drivers },
    ]
}

fn reg_string(k: &RegKey, name: &str) -> String {
    k.get_value::<String, _>(name).map(|s| s.trim().to_string()).unwrap_or_default()
}

/// The programs under the Uninstall keys of the machine and the user, 64 and 32 bit.
fn read_registry() -> Vec<Evidence> {
    static IS_SUFFIX: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"_is[0-9]+$").unwrap()); // "Ollama_is1"
    let mut out = Vec::new();
    for (hive, hive_name) in [(HKEY_LOCAL_MACHINE, "HKLM"), (HKEY_CURRENT_USER, "HKCU")] {
        for (view, view_name) in [(KEY_WOW64_64KEY, "64"), (KEY_WOW64_32KEY, "32")] {
            let access = KEY_READ | view;
            let Ok(root) = RegKey::predef(hive).open_subkey_with_flags(UNINSTALL_KEY, access) else {
                continue;
            };
            for sub in root.enum_keys().filter_map(Result::ok) {
                let Ok(k) = root.open_subkey_with_flags(&sub, access) else { continue };
                let mut name = reg_string(&k, "DisplayName");
                if name.is_empty() && !sub.starts_with('{') {
                    name = IS_SUFFIX.replace(&sub, "").into_owned();
                }
                if !name.is_empty() {
                    out.push(
                        Evidence::new(name, format!("registry {hive_name}/{view_name}"))
                            .publisher(reg_string(&k, "Publisher"))
                            .location(reg_string(&k, "InstallLocation")),
                    );
                }
            }
        }
    }
    out
}

/// Installed device drivers: they are not under the Uninstall key, but some keep data in
/// ProgramData (e.g. Goodix fingerprint readers).
fn read_drivers() -> Vec<Evidence> {
    const CLASS_KEY: &str = r"SYSTEM\CurrentControlSet\Control\Class";
    let Ok(root) = RegKey::predef(HKEY_LOCAL_MACHINE).open_subkey_with_flags(CLASS_KEY, KEY_READ) else {
        return Vec::new();
    };
    let mut seen = HashSet::new();
    let mut out = Vec::new();
    for class in root.enum_keys().filter_map(Result::ok) {
        let Ok(ck) = root.open_subkey_with_flags(&class, KEY_READ) else { continue };
        for dev in ck.enum_keys().filter_map(Result::ok) {
            // e.g. "Properties", readable only by the system
            let Ok(k) = ck.open_subkey_with_flags(&dev, KEY_QUERY_VALUE) else { continue };
            let provider = reg_string(&k, "ProviderName");
            let desc = reg_string(&k, "DriverDesc");
            if provider.is_empty() || !seen.insert(format!("{provider}|{desc}")) {
                continue;
            }
            // The device name counts only as an exact match: many are generic ("Audio").
            out.push(Evidence::new(desc, "driver").publisher(provider).exact_only());
        }
    }
    out
}

fn read_start_menu() -> Vec<Evidence> {
    let mut program_data = env("ProgramData");
    if program_data.is_empty() {
        program_data = r"C:\ProgramData".into();
    }
    let dirs = [
        pathutil::join(&program_data, r"Microsoft\Windows\Start Menu\Programs"),
        pathutil::join(&env("APPDATA"), r"Microsoft\Windows\Start Menu\Programs"),
    ];
    let mut out = Vec::new();
    for d in dirs {
        walk(&d, &mut |e, _| {
            if e.is_dir() {
                out.push(Evidence::new(&e.name, "Start menu"));
            } else if pathutil::ext(&e.name).eq_ignore_ascii_case(".lnk") {
                let stem = &e.name[..e.name.len() - 4];
                out.push(Evidence::new(stem, "Start menu"));
            }
            true
        });
    }
    out
}

/// Microsoft Store apps: they are not under the Uninstall key.
fn read_store_apps() -> Vec<Evidence> {
    static CN: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"CN=([^,]+)").unwrap());
    let text = run(
        "powershell",
        &[
            "-NoProfile",
            "-NonInteractive",
            "-Command",
            "[Console]::OutputEncoding=[Text.Encoding]::UTF8; Get-AppxPackage | ForEach-Object { $_.Name + '|' + $_.Publisher }",
        ],
    );
    let mut out = Vec::new();
    for l in lines(&text) {
        let (name, publisher) = l.split_once('|').unwrap_or((&l, ""));
        if name.is_empty() {
            continue;
        }
        let publisher = CN.captures(publisher).map_or(String::new(), |c| c[1].to_string());
        out.push(Evidence::new(name, "Store").publisher(publisher));
        // "SpotifyAB.SpotifyMusic" is also "SpotifyMusic"
        if let Some(i) = name.rfind('.') {
            out.push(Evidence::new(&name[i + 1..], "Store"));
        }
    }
    out
}

/// Running programs: they cover portable programs started from any folder.
fn read_processes() -> Vec<Evidence> {
    use windows_sys::Win32::Foundation::{CloseHandle, INVALID_HANDLE_VALUE};
    use windows_sys::Win32::System::Diagnostics::ToolHelp::{
        CreateToolhelp32Snapshot, PROCESSENTRY32W, Process32FirstW, Process32NextW, TH32CS_SNAPPROCESS,
    };

    let mut out = Vec::new();
    // SAFETY: plain Win32 calls; the snapshot handle is closed below.
    unsafe {
        let snap = CreateToolhelp32Snapshot(TH32CS_SNAPPROCESS, 0);
        if snap == INVALID_HANDLE_VALUE || snap.is_null() {
            return out;
        }
        let sysroot = pathutil::key(&env("SystemRoot"));
        let mut seen = HashSet::new();
        let mut pe: PROCESSENTRY32W = std::mem::zeroed();
        pe.dwSize = size_of::<PROCESSENTRY32W>() as u32;
        let mut ok = Process32FirstW(snap, &mut pe);
        while ok != 0 {
            if let Some(exe) = process_path(pe.th32ProcessID) {
                let k = pathutil::key(&exe);
                let in_system = sysroot != "." && pathutil::is_under(&k, &sysroot);
                if !in_system && seen.insert(k) {
                    let base = pathutil::base(&exe);
                    let stem = base.strip_suffix(pathutil::ext(&base)).unwrap_or(&base).to_string();
                    out.push(Evidence::new(stem, "running").location(pathutil::dir(&exe)).exact_only());
                }
            }
            ok = Process32NextW(snap, &mut pe);
        }
        CloseHandle(snap);
    }
    out
}

fn process_path(pid: u32) -> Option<String> {
    use windows_sys::Win32::Foundation::CloseHandle;
    use windows_sys::Win32::System::Threading::{
        OpenProcess, PROCESS_NAME_WIN32, PROCESS_QUERY_LIMITED_INFORMATION, QueryFullProcessImageNameW,
    };

    if pid == 0 {
        return None;
    }
    // SAFETY: the handle is checked and closed; the buffer outlives the call.
    unsafe {
        let h = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, 0, pid);
        if h.is_null() {
            return None;
        }
        let mut buf = vec![0u16; 32768];
        let mut size = buf.len() as u32;
        let ok = QueryFullProcessImageNameW(h, PROCESS_NAME_WIN32, buf.as_mut_ptr(), &mut size);
        CloseHandle(h);
        (ok != 0).then(|| String::from_utf16_lossy(&buf[..size as usize]))
    }
}

/// The variables of the user and of the system, as stored in the registry (not expanded).
pub fn env_variables() -> Vec<EnvVar> {
    let keys = [
        ("user", HKEY_CURRENT_USER, "Environment"),
        ("system", HKEY_LOCAL_MACHINE, r"SYSTEM\CurrentControlSet\Control\Session Manager\Environment"),
    ];
    let mut out = Vec::new();
    for (scope, hive, path) in keys {
        let Ok(key) = RegKey::predef(hive).open_subkey_with_flags(path, KEY_QUERY_VALUE) else { continue };
        for (name, value) in key.enum_values().flatten() {
            if let Ok(value) = String::from_reg_value(&value) {
                out.push(EnvVar { scope: scope.into(), name, value });
            }
        }
    }
    out
}

/// Folders of Windows itself, left out of the PATH evidence.
pub fn is_system_path_dir(d: &str) -> bool {
    let root = env("SystemRoot");
    !root.is_empty() && pathutil::is_under(&pathutil::key(d), &pathutil::key(&root))
}

static PATH_EXTS: LazyLock<HashSet<String>> = LazyLock::new(|| {
    let mut exts: HashSet<String> = [".exe", ".cmd", ".bat", ".ps1"].iter().map(|s| s.to_string()).collect();
    for x in env("PATHEXT").split(';').filter(|x| !x.is_empty()) {
        exts.insert(x.to_lowercase());
    }
    exts
});

/// The command name of a program in a PATH folder.
pub fn path_program(e: &Ent) -> Option<String> {
    if e.is_dir() {
        return None;
    }
    let ext = pathutil::ext(&e.name);
    PATH_EXTS.contains(&ext.to_lowercase()).then(|| e.name[..e.name.len() - ext.len()].to_string())
}

pub fn is_library(name: &str) -> bool {
    pathutil::ext(name).eq_ignore_ascii_case(".dll")
}

/// An executable of a program, not an installer or an updater.
pub fn app_program(e: &Ent) -> bool {
    !e.is_dir()
        && pathutil::ext(&e.name).eq_ignore_ascii_case(".exe")
        && !super::NOT_APP_EXE.is_match(&e.name)
}

/// Symbolic links, junctions and other reparse points, which are not followed.
pub fn is_reparse(m: &Metadata) -> bool {
    const FILE_ATTRIBUTE_REPARSE_POINT: u32 = 0x400;
    m.file_attributes() & FILE_ATTRIBUTE_REPARSE_POINT != 0
}
