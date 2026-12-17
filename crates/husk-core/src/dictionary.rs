//! The dictionary of known programs (one TOML file per system, built in) and the user's own
//! entries (`apps.user.toml`, `ignore.txt`).

use std::collections::{HashMap, HashSet};

use serde::Serialize;
use toml::{Table, Value};

use crate::pathutil;
use crate::wildcard;

const WINDOWS_TOML: &str = include_str!("../../../dictionary/windows.toml");
const LINUX_TOML: &str = include_str!("../../../dictionary/linux.toml");
const DARWIN_TOML: &str = include_str!("../../../dictionary/darwin.toml");

/// The built-in dictionary of a system (`windows`, `linux`, `macos`): file name and text.
pub fn builtin(os: &str) -> (&'static str, &'static str) {
    match os {
        "windows" => ("windows.toml", WINDOWS_TOML),
        "macos" | "darwin" => ("darwin.toml", DARWIN_TOML),
        _ => ("linux.toml", LINUX_TOML),
    }
}

/// A folder or file of a program; it may contain wildcards and variables.
#[derive(Clone, Debug, Serialize)]
pub struct PathSpec {
    pub pattern: String,
    pub kind: String,
}

/// A program (`[[app]]`) or a folder shared by several programs (`[[shared]]`).
#[derive(Clone, Debug, Default, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Entry {
    pub name: String,
    /// `built-in`, `user` or both (`built-in + user`).
    pub origin: String,
    pub category: String,
    pub shared: bool,
    /// Patterns matched against the installed program names.
    pub names: Vec<String>,
    /// Commands looked up in PATH.
    pub exe: Vec<String>,
    /// Files or folders that exist only while the program is installed.
    pub files: Vec<String>,
    pub paths: Vec<PathSpec>,
    /// Environment variables the program sets (`JAVA_HOME`, `OLLAMA_*`): left behind when it is
    /// not installed.
    pub env: Vec<String>,
    pub notes: String,
    pub clean: String,
    pub installed: bool,
    pub detected_by: String,
}

/// The entries and the exclusions.
#[derive(Clone, Debug, Default, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Dictionary {
    entries: Vec<Entry>,
    #[serde(skip)]
    index: HashMap<String, usize>,
    #[serde(skip)]
    pub ignore_names: HashSet<String>,
    #[serde(skip)]
    pub ignore_paths: HashSet<String>,
    /// Environment variables never reported (patterns, lowercase).
    #[serde(skip)]
    pub ignore_env: Vec<String>,
    /// The files loaded, e.g. `windows.toml (built-in)`.
    pub loaded: Vec<String>,
    pub errors: Vec<String>,
}

/// A dictionary folder that exists on disk.
#[derive(Clone, Debug)]
pub struct Resolved {
    pub entry: usize,
    pub kind: String,
    pub path: String,
}

/// The existing files matching one path pattern of an entry.
#[derive(Clone, Debug)]
pub struct FileGroup {
    pub entry: usize,
    pub kind: String,
    /// The expanded pattern, e.g. `C:\Users\me\jcef_*.log`.
    pub pattern: String,
    pub files: Vec<String>,
}

impl Dictionary {
    pub fn new() -> Self {
        Self::default()
    }

    /// The entries in load order.
    pub fn entries(&self) -> &[Entry] {
        &self.entries
    }

    pub fn entry(&self, i: usize) -> &Entry {
        &self.entries[i]
    }

    pub fn len(&self) -> usize {
        self.entries.len()
    }

    pub fn is_empty(&self) -> bool {
        self.entries.is_empty()
    }

    /// Loads the built-in dictionary of this system and the user's files.
    pub fn load_all() -> Self {
        let mut d = Self::new();
        let (name, data) = builtin(std::env::consts::OS);
        d.load(name, data, "built-in");
        for dir in user_dirs() {
            d.load_file(&pathutil::join(&dir, "apps.user.toml"), "user");
            d.load_ignore_txt(&pathutil::join(&dir, "ignore.txt"));
        }
        d
    }

    /// Loads a file if it exists.
    pub fn load_file(&mut self, file: &str, origin: &str) {
        match std::fs::read_to_string(file) {
            Ok(data) => self.load(&pathutil::base(file), &data, origin),
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => {}
            Err(e) => self.errors.push(format!("{file}: {e}")),
        }
    }

    /// Adds the entries of a TOML file. An entry with the same name as one already loaded extends
    /// it: detection rules and paths are merged; category, notes and clean (when set) replace the
    /// previous values.
    pub fn load(&mut self, name: &str, data: &str, origin: &str) {
        let table: Table = match data.parse() {
            Ok(t) => t,
            Err(e) => {
                self.errors.push(format!("{name}: {}", e.to_string().trim_end()));
                return;
            }
        };
        for (section, shared) in [("app", false), ("shared", true)] {
            let Some(items) = table.get(section).and_then(Value::as_array) else { continue };
            for item in items {
                let Some(item) = item.as_table() else { continue };
                match parse_entry(item, origin, shared) {
                    Ok(e) => self.add(e),
                    Err(e) => self.errors.push(format!("{name}: {e}")),
                }
            }
        }
        if let Some(ignore) = table.get("ignore").and_then(Value::as_table) {
            for n in str_list(ignore.get("names")) {
                self.ignore_names.insert(n.to_lowercase());
            }
            for p in str_list(ignore.get("paths")) {
                self.ignore_paths.insert(pathutil::key(&pathutil::expand(&p)));
            }
            for v in str_list(ignore.get("env")) {
                self.ignore_env.push(v.to_lowercase());
            }
        }
        self.loaded.push(format!("{name} ({origin})"));
    }

    fn add(&mut self, e: Entry) {
        let key = e.name.to_lowercase();
        let Some(&i) = self.index.get(&key) else {
            self.index.insert(key, self.entries.len());
            self.entries.push(e);
            return;
        };
        let base = &mut self.entries[i];
        base.origin = format!("{} + {}", base.origin, e.origin);
        if !e.category.is_empty() {
            base.category = e.category;
        }
        base.names.extend(e.names);
        base.exe.extend(e.exe);
        base.files.extend(e.files);
        base.paths.extend(e.paths);
        base.env.extend(e.env);
        if !e.notes.is_empty() {
            base.notes = e.notes;
        }
        if !e.clean.is_empty() {
            base.clean = e.clean;
        }
    }

    /// Reads a simple exclusion file: one folder name or path per line.
    pub fn load_ignore_txt(&mut self, file: &str) {
        let Ok(data) = std::fs::read_to_string(file) else { return };
        for line in data.lines() {
            let t = line.trim();
            if t.is_empty() || t.starts_with('#') {
                continue;
            }
            if t.contains(['\\', '/', '%', '$', '~']) {
                self.ignore_paths.insert(pathutil::key(&pathutil::expand(t)));
            } else {
                self.ignore_names.insert(t.to_lowercase());
            }
        }
    }

    /// Marks the entries whose program is installed.
    pub fn detect(&mut self, installed_names: &[String], path_exes: &HashSet<String>) {
        let lowered: Vec<String> = installed_names.iter().map(|n| n.to_lowercase()).collect();
        for e in &mut self.entries {
            e.installed = false;
            e.detected_by.clear();
            if e.shared {
                continue;
            }
            let mut how = String::new();
            'names: for pat in &e.names {
                let pat = pat.to_lowercase();
                for (i, low) in lowered.iter().enumerate() {
                    if wildcard::matches(&pat, low) {
                        how = format!("installed: {}", installed_names[i]);
                        break 'names;
                    }
                }
            }
            if how.is_empty()
                && let Some(x) = e.exe.iter().find(|x| path_exes.contains(&x.to_lowercase()))
            {
                how = format!("executable in PATH: {x}");
            }
            if how.is_empty()
                && let Some(f) = e.files.iter().find(|f| !wildcard::glob(&pathutil::expand(f)).is_empty())
            {
                how = format!("file found: {f}");
            }
            e.installed = !how.is_empty();
            e.detected_by = how;
        }
    }

    /// The files (not folders) matched by the dictionary paths, one group per pattern. A file
    /// matched by several patterns belongs to the first one.
    pub fn resolve_files(&self) -> Vec<FileGroup> {
        let mut out = Vec::new();
        let mut seen = HashSet::new();
        for (i, e) in self.entries.iter().enumerate() {
            for ps in &e.paths {
                let pattern = pathutil::expand(&ps.pattern);
                let mut files = Vec::new();
                for p in wildcard::glob(&pattern) {
                    let is_file = std::fs::symlink_metadata(&p).is_ok_and(|m| m.file_type().is_file());
                    if is_file && seen.insert(pathutil::key(&p)) {
                        files.push(p);
                    }
                }
                if !files.is_empty() {
                    out.push(FileGroup { entry: i, kind: ps.kind.clone(), pattern, files });
                }
            }
        }
        out
    }

    /// The existing dictionary folders, by key.
    pub fn resolve_paths(&self) -> HashMap<String, Resolved> {
        let mut out = HashMap::new();
        for (i, e) in self.entries.iter().enumerate() {
            for ps in &e.paths {
                for p in wildcard::glob(&pathutil::expand(&ps.pattern)) {
                    if !std::fs::metadata(&p).is_ok_and(|m| m.is_dir()) {
                        continue;
                    }
                    out.entry(pathutil::key(&p)).or_insert(Resolved {
                        entry: i,
                        kind: ps.kind.clone(),
                        path: p,
                    });
                }
            }
        }
        out
    }

    /// The entry whose folders contain `p` (`p` itself or one of its ancestors), whether or not
    /// the folder exists. When several entries match, the most specific wins.
    pub fn owner(&self, p: &str) -> Option<&Entry> {
        let sep = std::path::MAIN_SEPARATOR;
        let key = pathutil::key(p);
        let parts: Vec<&str> = key.split(sep).collect();
        let mut best: Option<&Entry> = None;
        let mut best_len = 0;
        for e in &self.entries {
            for ps in &e.paths {
                let pattern_key = pathutil::key(&pathutil::expand(&ps.pattern));
                let pattern: Vec<&str> = pattern_key.split(sep).collect();
                if pattern.len() <= best_len || pattern.len() > parts.len() {
                    continue;
                }
                if pattern.iter().zip(&parts).all(|(pat, part)| wildcard::matches(pat, part)) {
                    best = Some(e);
                    best_len = pattern.len();
                }
            }
        }
        best
    }

    /// The entry that sets the environment variable `name` (case is ignored).
    pub fn env_owner(&self, name: &str) -> Option<&Entry> {
        let name = name.to_lowercase();
        self.entries.iter().find(|e| e.env.iter().any(|p| wildcard::matches(&p.to_lowercase(), &name)))
    }

    /// Whether the environment variable `name` is excluded with `[ignore] env`.
    pub fn ignores_env(&self, name: &str) -> bool {
        let name = name.to_lowercase();
        self.ignore_env.iter().any(|p| wildcard::matches(p, &name))
    }
}

fn str_list(v: Option<&Value>) -> Vec<String> {
    v.and_then(Value::as_array)
        .map(|list| list.iter().filter_map(Value::as_str).map(str::to_string).collect())
        .unwrap_or_default()
}

fn str_of<'a>(m: &'a Table, key: &str) -> &'a str {
    m.get(key).and_then(Value::as_str).unwrap_or("")
}

fn parse_entry(m: &Table, origin: &str, shared: bool) -> Result<Entry, String> {
    let name = str_of(m, "name");
    if name.is_empty() {
        return Err(format!("[[{}]] entry without 'name'", if shared { "shared" } else { "app" }));
    }
    let mut e = Entry {
        name: name.into(),
        origin: origin.into(),
        shared,
        category: str_of(m, "category").into(),
        clean: str_of(m, "clean").into(),
        ..Default::default()
    };
    let notes: Vec<&str> = ["used_by", "notes"]
        .iter()
        .map(|k| str_of(m, k))
        .filter(|s| !s.is_empty())
        .map(|s| s.strip_suffix('.').unwrap_or(s))
        .collect();
    if !notes.is_empty() {
        e.notes = format!("{}.", notes.join(". "));
    }
    if let Some(det) = m.get("detect").and_then(Value::as_table) {
        e.names = str_list(det.get("names"));
        e.exe = str_list(det.get("exe"));
        e.files = str_list(det.get("files"));
    }
    e.env = str_list(m.get("env"));
    let def_kind = str_of(m, "kind");
    if let Some(p) = m.get("path").and_then(Value::as_str) {
        e.paths.push(PathSpec { pattern: p.into(), kind: def_kind.into() });
    }
    if let Some(list) = m.get("paths").and_then(Value::as_array) {
        for it in list {
            match it {
                Value::String(p) => e.paths.push(PathSpec { pattern: p.clone(), kind: def_kind.into() }),
                Value::Table(t) => {
                    let p = str_of(t, "path");
                    if p.is_empty() {
                        return Err(format!("{name}: path entry without 'path'"));
                    }
                    let kind = match str_of(t, "kind") {
                        "" => def_kind,
                        k => k,
                    };
                    e.paths.push(PathSpec { pattern: p.into(), kind: kind.into() });
                }
                _ => {}
            }
        }
    }
    Ok(e)
}

/// The folders searched for `apps.user.toml` and `ignore.txt`: the folder of the executable and
/// the user's configuration folder (`%APPDATA%\husk`, `~/.config/husk`,
/// `~/Library/Application Support/husk`).
pub fn user_dirs() -> Vec<String> {
    let mut dirs = Vec::new();
    if let Ok(exe) = std::env::current_exe() {
        dirs.push(pathutil::dir(&exe.to_string_lossy()));
    }
    if let Some(cfg) = config_dir() {
        dirs.push(cfg);
    }
    dirs
}

/// The configuration folder of Husk: `apps.user.toml`, `ignore.txt` and the window's settings.
pub fn config_dir() -> Option<String> {
    pathutil::user_config_dir().map(|c| pathutil::join(&c, "husk"))
}
