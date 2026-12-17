//! Everything that depends on the operating system: the folders to scan, the sources of
//! installed programs and the PATH variable.

use std::collections::{HashMap, HashSet};
use std::fs::Metadata;
use std::process::Command;
use std::sync::{LazyLock, Mutex};
use std::time::UNIX_EPOCH;

use regex::Regex;

use crate::model::Evidence;
use crate::pathutil;

#[cfg(windows)]
mod windows;
#[cfg(windows)]
pub use windows::*;

#[cfg(unix)]
mod unix;
#[cfg(unix)]
pub use unix::*;

#[cfg(target_os = "macos")]
mod macos;
#[cfg(target_os = "macos")]
pub use macos::*;

#[cfg(all(unix, not(target_os = "macos")))]
mod linux;
#[cfg(all(unix, not(target_os = "macos")))]
pub use linux::*;

/// A folder whose first-level subfolders are scanned.
#[derive(Clone, Debug)]
pub struct Root {
    pub path: String,
    pub area: &'static str,
    /// A program folder: subfolders with executables are portable programs.
    pub program_area: bool,
    /// Only subfolders whose name starts with a dot.
    pub dot_only: bool,
}

impl Root {
    pub fn new(path: impl Into<String>, area: &'static str) -> Self {
        Root { path: path.into(), area, program_area: false, dot_only: false }
    }

    pub fn programs(mut self) -> Self {
        self.program_area = true;
        self
    }

    pub fn dot_only(mut self) -> Self {
        self.dot_only = true;
        self
    }
}

/// A source of installed programs.
pub struct Source {
    pub label: &'static str,
    pub read: fn() -> Vec<Evidence>,
}

/// An environment variable as it is stored, before its own variables are expanded.
#[derive(Clone, Debug)]
pub struct EnvVar {
    /// `user`, `system` or `process`.
    pub scope: String,
    pub name: String,
    pub value: String,
}

/// A directory entry, without following links.
pub struct Ent {
    pub name: String,
    pub path: String,
    meta: Option<Metadata>,
}

impl Ent {
    pub fn is_dir(&self) -> bool {
        self.meta.as_ref().is_some_and(|m| m.is_dir())
    }

    /// A regular file, not a link.
    pub fn is_file(&self) -> bool {
        self.meta.as_ref().is_some_and(|m| m.is_file()) && !self.is_link()
    }

    /// A link that must not be followed: symbolic links and, on Windows, every reparse point
    /// (junctions, cloud placeholders). An entry that cannot be read counts as one.
    pub fn is_link(&self) -> bool {
        match &self.meta {
            None => true,
            Some(m) => m.file_type().is_symlink() || is_reparse(m),
        }
    }

    pub fn size(&self) -> u64 {
        self.meta.as_ref().map_or(0, |m| m.len())
    }

    /// The modification time in Unix seconds, 0 when unknown.
    pub fn modified(&self) -> i64 {
        self.meta.as_ref().map_or(0, unix_time)
    }

    pub fn metadata(&self) -> Option<&Metadata> {
        self.meta.as_ref()
    }
}

/// The modification time of a file in Unix seconds, 0 when unknown.
pub fn unix_time(m: &Metadata) -> i64 {
    m.modified().ok().and_then(|t| t.duration_since(UNIX_EPOCH).ok()).map_or(0, |d| d.as_secs() as i64)
}

/// The entries of a folder sorted by name, as Go's `os.ReadDir`; empty when it cannot be read.
pub fn read_dir(dir: &str) -> Vec<Ent> {
    let Ok(rd) = std::fs::read_dir(dir) else { return Vec::new() };
    let mut out: Vec<Ent> = rd
        .filter_map(Result::ok)
        .map(|e| {
            let name = e.file_name().to_string_lossy().into_owned();
            Ent { path: pathutil::join(dir, &name), name, meta: e.metadata().ok() }
        })
        .collect();
    out.sort_by(|a, b| a.name.cmp(&b.name));
    out
}

/// Every entry below `dir` (not `dir` itself), depth first in name order, without following
/// links. `visit` returns false to skip the contents of a folder.
pub fn walk(dir: &str, visit: &mut dyn FnMut(&Ent, usize) -> bool) {
    fn inner(dir: &str, depth: usize, visit: &mut dyn FnMut(&Ent, usize) -> bool) {
        for e in read_dir(dir) {
            let descend = visit(&e, depth);
            if descend && e.is_dir() && !e.is_link() {
                inner(&e.path, depth + 1, visit);
            }
        }
    }
    inner(dir, 1, visit);
}

/// Excludes installers, uninstallers and updaters from the executables of portable programs.
static NOT_APP_EXE: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"(?i)^(unins|uninstall|setup|install|update|vc_?redist|dotnet)").unwrap());

/// The roots that exist, without duplicates.
pub fn existing_roots() -> Vec<Root> {
    let mut seen = HashSet::new();
    roots()
        .into_iter()
        .filter(|r| !r.path.is_empty())
        .filter(|r| std::fs::metadata(&r.path).is_ok_and(|m| m.is_dir()))
        .filter(|r| seen.insert(pathutil::key(&r.path)))
        .collect()
}

/// Whether an area of the roots holds programs.
pub fn is_program_area(area: &str) -> bool {
    roots().iter().any(|r| r.area == area && r.program_area)
}

/// The folders of the process PATH, cleaned of spaces and quotes.
fn process_path() -> Vec<String> {
    let Some(path) = std::env::var_os("PATH") else { return Vec::new() };
    std::env::split_paths(&path)
        .map(|d| d.to_string_lossy().trim().trim_matches('"').to_string())
        .filter(|d| !d.is_empty())
        .collect()
}

/// The executables in the process PATH: evidence, and the lowercase names for `detect.exe`.
/// Folders without executables (entries left behind by an uninstaller) are skipped.
pub fn path_executables() -> (Vec<Evidence>, HashSet<String>) {
    let mut out = Vec::new();
    let mut seen = HashSet::new();
    for d in process_path() {
        if is_system_path_dir(&d) {
            continue;
        }
        let stems: Vec<String> = read_dir(&d).iter().filter_map(path_program).collect();
        if stems.is_empty() {
            continue;
        }
        out.push(Evidence::new(pathutil::base(&pathutil::clean(&d)), "PATH").location(&d));
        for s in stems {
            if seen.insert(s.to_lowercase()) {
                out.push(Evidence::new(s, format!("PATH ({d})")).exact_only());
            }
        }
    }
    (out, seen)
}

static EXE_CACHE: LazyLock<Mutex<HashMap<String, Vec<String>>>> = LazyLock::new(Default::default);

/// Programs in the first two levels of a folder, at most three: a hint of a portable program
/// (installed from a zip file).
pub fn find_executables(dir: &str) -> Vec<String> {
    if let Some(found) = EXE_CACHE.lock().unwrap().get(dir) {
        return found.clone();
    }
    const DEPTH: usize = 2;
    const LIMIT: usize = 3;
    let mut found = Vec::new();
    let mut level = vec![dir.to_string()];
    'search: for _ in 0..DEPTH {
        let mut next = Vec::new();
        for d in &level {
            for e in read_dir(d) {
                if e.is_link() {
                    continue;
                }
                if app_program(&e) {
                    found.push(e.name.clone());
                    if found.len() >= LIMIT {
                        break 'search;
                    }
                    continue;
                }
                if e.is_dir() {
                    next.push(e.path);
                }
            }
        }
        level = next;
    }
    EXE_CACHE.lock().unwrap().insert(dir.to_string(), found.clone());
    found
}

/// For the dictionary only: the folders of the program areas that contain executables, by
/// folder name and by executable name.
pub fn portable_programs(roots: &[Root]) -> Vec<Evidence> {
    let mut out = Vec::new();
    for r in roots.iter().filter(|r| r.program_area) {
        for e in read_dir(&r.path) {
            if !e.is_dir() || e.is_link() {
                continue;
            }
            let exes = find_executables(&e.path);
            if exes.is_empty() {
                continue;
            }
            let src = format!("executables in {}", e.path);
            out.push(Evidence::new(&e.name, &src).location(&e.path).dict_only());
            for x in exes {
                let stem = x.strip_suffix(pathutil::ext(&x)).unwrap_or(&x).to_string();
                out.push(Evidence::new(stem, &src).location(&e.path).dict_only());
            }
        }
    }
    out
}

/// Whether a PATH folder contains anything executable, libraries included: some entries exist
/// only to load them.
pub fn has_programs(dir: &str) -> bool {
    read_dir(dir).iter().any(|e| path_program(e).is_some() || is_library(&e.name))
}

/// Runs a command and returns its output, empty on error. No console window on Windows.
pub fn run(name: &str, args: &[&str]) -> String {
    let mut cmd = Command::new(name);
    cmd.args(args).stdin(std::process::Stdio::null()).stderr(std::process::Stdio::null());
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        const CREATE_NO_WINDOW: u32 = 0x0800_0000;
        cmd.creation_flags(CREATE_NO_WINDOW);
    }
    match cmd.output() {
        Ok(out) if out.status.success() => String::from_utf8_lossy(&out.stdout).into_owned(),
        _ => String::new(),
    }
}

/// The non-empty lines of a text, trimmed.
pub fn lines(s: &str) -> Vec<String> {
    s.lines().map(str::trim).filter(|l| !l.is_empty()).map(str::to_string).collect()
}

/// The home folder, empty when unknown.
pub fn home() -> String {
    pathutil::home_dir().unwrap_or_default()
}

/// Opens a file, a folder or a URL with the default application.
pub fn open(target: &str) -> std::io::Result<()> {
    #[cfg(windows)]
    let mut cmd = {
        let mut c = Command::new("rundll32");
        c.args(["url.dll,FileProtocolHandler", target]);
        c
    };
    #[cfg(target_os = "macos")]
    let mut cmd = {
        let mut c = Command::new("open");
        c.arg(target);
        c
    };
    #[cfg(all(unix, not(target_os = "macos")))]
    let mut cmd = {
        let mut c = Command::new("xdg-open");
        c.arg(target);
        c
    };
    cmd.spawn().map(|_| ())
}
