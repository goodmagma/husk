//! What Linux and macOS share: the PATH of the process, executables, processes from `ps`.

use std::fs::Metadata;
use std::os::unix::fs::PermissionsExt;
use std::sync::LazyLock;

use regex::Regex;

use super::{Ent, EnvVar, lines, run};
use crate::model::Evidence;
use crate::pathutil;

/// The environment of the process: Linux and macOS have no single place where variables are set
/// (shell profiles, launchd, systemd).
pub fn env_variables() -> Vec<EnvVar> {
    std::env::vars_os()
        .map(|(k, v)| EnvVar {
            scope: "process".into(),
            name: k.to_string_lossy().into_owned(),
            value: v.to_string_lossy().into_owned(),
        })
        .collect()
}

/// Folders of the system itself, left out of the PATH evidence.
pub fn is_system_path_dir(d: &str) -> bool {
    let k = pathutil::key(d);
    ["/bin", "/sbin", "/usr/bin", "/usr/sbin", "/usr/libexec", "/System"]
        .iter()
        .any(|s| k == pathutil::key(s))
}

pub fn is_executable(e: &Ent) -> bool {
    e.metadata().is_some_and(|m| m.is_file() && m.permissions().mode() & 0o111 != 0)
}

/// The command name of a program in a PATH folder.
pub fn path_program(e: &Ent) -> Option<String> {
    is_executable(e).then(|| e.name.clone())
}

static LIBRARY: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"\.(so(\.[0-9]+)*|dylib)$").unwrap());

pub fn is_library(name: &str) -> bool {
    LIBRARY.is_match(name)
}

/// Symbolic links, which are not followed.
pub fn is_reparse(m: &Metadata) -> bool {
    m.file_type().is_symlink()
}

/// System files of the home folder that are never listed.
pub fn is_system_file(name: &str) -> bool {
    matches!(name, ".DS_Store" | ".localized" | ".CFUserTextEncoding")
}

/// The full paths of the running processes, from `ps`.
pub fn read_unix_processes(args: &[&str]) -> Vec<Evidence> {
    let mut seen = std::collections::HashSet::new();
    let mut out = Vec::new();
    for exe in lines(&run("ps", args)) {
        if !pathutil::is_abs(&exe) || is_system_path_dir(&pathutil::dir(&exe)) || !seen.insert(exe.clone()) {
            continue;
        }
        out.push(process_evidence(&exe));
    }
    out
}

pub fn process_evidence(exe: &str) -> Evidence {
    Evidence::new(pathutil::base(exe), "running").location(pathutil::dir(exe)).exact_only()
}

pub(super) fn lower_set(items: &[&str]) -> std::collections::HashSet<String> {
    items.iter().map(|s| s.to_lowercase()).collect()
}
