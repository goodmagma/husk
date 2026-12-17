//! Scans the folders and classifies them.

use std::collections::{BTreeMap, HashMap, HashSet};
use std::sync::Mutex;
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::time::Instant;

use serde::Serialize;

use crate::dictionary::{Dictionary, Entry, Resolved};
use crate::matcher::Matcher;
use crate::model::{EnvIssue, Evidence, Finding, ItemType, Origin, Status};
use crate::{pathutil, platform};

mod envcheck;
mod files;

pub use envcheck::{Lookup, Owner, check_env};

/// The parameters of a scan.
#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Options {
    /// Days without changes before a folder is an orphan.
    pub days: i64,
    /// The minimum size in bytes of the folders found by the heuristic.
    pub min_size: u64,
    /// Include the system folders.
    pub all: bool,
    pub workers: usize,
}

impl Default for Options {
    fn default() -> Self {
        Options { days: 90, min_size: 0, all: false, workers: 8 }
    }
}

/// The evidence collected from a source.
#[derive(Clone, Debug, Serialize)]
pub struct SourceCount {
    pub label: String,
    pub count: usize,
}

/// The outcome of a scan.
#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Report {
    pub options: Options,
    /// Unix seconds.
    pub started: i64,
    pub duration_ms: u64,
    pub results: Vec<Finding>,
    pub env_issues: Vec<EnvIssue>,
    pub evidence: Vec<Evidence>,
    pub sources: Vec<SourceCount>,
    pub dictionary: Dictionary,
    /// Dictionary entries detected as installed.
    pub installed: usize,
    /// `[[app]]` dictionary entries.
    pub apps: usize,
    /// Dictionary folders found on disk.
    pub known_paths: usize,
}

/// The scan was cancelled.
#[derive(Debug)]
pub struct Cancelled;

impl std::fmt::Display for Cancelled {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("scan cancelled")
    }
}

impl std::error::Error for Cancelled {}

/// Receives the progress: the current phase and, while measuring, the folders done and their
/// total.
pub type Progress<'a> = &'a (dyn Fn(&str, usize, usize) + Sync);

/// Runs a full scan. `cancel` stops it at the next folder.
pub fn run(opt: Options, progress: Progress, cancel: &AtomicBool) -> Result<Report, Cancelled> {
    let started = chrono::Local::now().timestamp();
    let clock = Instant::now();
    let workers = opt.workers.max(1);
    let check = || if cancel.load(Ordering::Relaxed) { Err(Cancelled) } else { Ok(()) };

    // 1) Installed programs
    progress("Collecting installed programs", 0, 0);
    let mut evidence = Vec::new();
    let mut sources = Vec::new();
    for src in platform::sources() {
        let items = (src.read)();
        sources.push(SourceCount { label: src.label.into(), count: items.len() });
        evidence.extend(items);
        check()?;
    }
    let (path_ev, path_exes) = platform::path_executables();
    sources.push(SourceCount { label: "PATH".into(), count: path_ev.len() });
    evidence.extend(path_ev);
    let roots = platform::existing_roots();
    let portable = platform::portable_programs(&roots);
    sources.push(SourceCount { label: "portable".into(), count: portable.len() });
    evidence.extend(portable.iter().cloned());
    check()?;

    let mut matcher = Matcher::new();
    let mut installed_names = Vec::new();
    for ev in &evidence {
        matcher.add(ev);
        if !ev.source.starts_with("PATH") {
            installed_names.push(ev.name.clone());
        }
    }

    // 2) Dictionary
    progress("Loading the dictionary", 0, 0);
    let mut dict = Dictionary::load_all();
    dict.detect(&installed_names, &path_exes);
    let dict_index = dict.resolve_paths();
    let apps = dict.entries().iter().filter(|e| !e.shared).count();
    let installed = dict.entries().iter().filter(|e| e.installed).count();
    let mut portable_owner: HashMap<String, Vec<String>> = HashMap::new();
    for e in dict.entries().iter().filter(|e| e.installed) {
        let Some(hit) = e.detected_by.strip_prefix("installed: ") else { continue };
        for ev in portable.iter().filter(|ev| ev.name == hit) {
            push_unique(portable_owner.entry(pathutil::key(&ev.location)).or_default(), &e.name);
        }
    }

    let is_ignored = |p: &str, area: &str| {
        let (k, name) = (pathutil::key(p), pathutil::base(p));
        if dict.ignore_paths.contains(&k) || dict.ignore_names.contains(&name.to_lowercase()) {
            return true;
        }
        if dict_index.contains_key(&k) {
            return false; // the dictionary takes precedence over the built-in exclusions
        }
        platform::is_system_folder(&name, area)
    };

    // 3) Folders to scan
    let mut candidates = enumerate(&roots);
    let mut cand_keys: HashSet<String> = candidates.iter().map(|c| pathutil::key(&c.path)).collect();
    let mut ignored_keys = HashSet::new();
    for c in &mut candidates {
        c.ignored = is_ignored(&c.path, c.area);
        if c.ignored {
            ignored_keys.insert(pathutil::key(&c.path));
        }
    }
    let mut contains: HashMap<String, Vec<String>> = HashMap::new();
    let sorted: BTreeMap<&String, &Resolved> = dict_index.iter().collect();
    for (k, res) in sorted {
        if cand_keys.contains(k) {
            continue;
        }
        // A deeper folder: when an ancestor is scanned, it is noted there.
        let mut ancestor = None;
        let mut parent = pathutil::parent(k);
        while let Some(p) = parent {
            if cand_keys.contains(&p) {
                ancestor = Some(p);
                break;
            }
            parent = pathutil::parent(&p);
        }
        match ancestor {
            Some(a) if !ignored_keys.contains(&a) => {
                push_unique(contains.entry(a).or_default(), &dict.entry(res.entry).name);
            }
            _ => {
                candidates.push(Candidate { path: res.path.clone(), area: "Dictionary", ignored: false });
                cand_keys.insert(k.clone());
            }
        }
    }
    let todo: Vec<Candidate> = candidates.into_iter().filter(|c| opt.all || !c.ignored).collect();

    // 4) Measurement and classification
    let now = chrono::Local::now().timestamp();
    let ctx = Classify {
        opt: &opt,
        now,
        dict: &dict,
        dict_index: &dict_index,
        contains: &contains,
        portable_owner: &portable_owner,
        matcher: &matcher,
    };
    let next = AtomicUsize::new(0);
    let done = Mutex::new(0usize);
    let slots: Vec<Mutex<Option<Finding>>> = todo.iter().map(|_| Mutex::new(None)).collect();
    std::thread::scope(|s| {
        for _ in 0..workers.min(todo.len().max(1)) {
            s.spawn(|| {
                loop {
                    let i = next.fetch_add(1, Ordering::Relaxed);
                    if i >= todo.len() || cancel.load(Ordering::Relaxed) {
                        break;
                    }
                    let m = measure(&todo[i].path, cancel);
                    *slots[i].lock().unwrap() = ctx.classify(&todo[i], m);
                    let mut d = done.lock().unwrap();
                    *d += 1;
                    progress("Scanning folders", *d, todo.len());
                }
            });
        }
    });
    check()?;
    let mut results: Vec<Finding> = slots.into_iter().filter_map(|s| s.into_inner().unwrap()).collect();

    // 5) Files: dictionary patterns and loose files in the profile folder
    progress("Scanning files", 0, 0);
    let ignored_file = |p: &str| {
        dict.ignore_paths.contains(&pathutil::key(p))
            || dict.ignore_names.contains(&pathutil::base(p).to_lowercase())
    };
    results.extend(files::scan_files(&dict, &roots, &opt, now, &ignored_file));
    results.sort_by(|a, b| a.status.order().cmp(&b.status.order()).then(b.size.cmp(&a.size)));

    // 6) Environment variables
    progress("Checking environment variables", 0, 0);
    let owner = |e: &Entry| Owner { name: e.name.clone(), shared: e.shared, installed: e.installed };
    let env_issues = check_env(
        &platform::env_variables(),
        &results,
        &Lookup {
            path_owner: &|p: &str| dict.owner(p).map(owner),
            var_owner: &|n: &str| dict.env_owner(n).map(owner),
            ignored: &|n: &str| dict.ignores_env(n),
        },
    );

    Ok(Report {
        options: opt,
        started,
        duration_ms: clock.elapsed().as_millis() as u64,
        results,
        env_issues,
        evidence,
        sources,
        dictionary: dict,
        installed,
        apps,
        known_paths: dict_index.len(),
    })
}

struct Candidate {
    path: String,
    area: &'static str,
    ignored: bool,
}

fn enumerate(roots: &[platform::Root]) -> Vec<Candidate> {
    let root_keys: HashSet<String> = roots.iter().map(|r| pathutil::key(&r.path)).collect();
    let mut out = Vec::new();
    for r in roots {
        for e in platform::read_dir(&r.path) {
            if !e.is_dir() || e.is_link() || (r.dot_only && !e.name.starts_with('.')) {
                continue;
            }
            // a root of its own is scanned as such
            if root_keys.contains(&pathutil::key(&e.path)) {
                continue;
            }
            out.push(Candidate { path: e.path, area: r.area, ignored: false });
        }
    }
    out
}

#[derive(Clone, Copy, Default)]
pub(crate) struct Measurement {
    pub size: u64,
    pub files: u64,
    pub last: i64,
}

fn measure(dir: &str, cancel: &AtomicBool) -> Measurement {
    let mut m = Measurement {
        last: std::fs::metadata(dir).map_or(0, |md| platform::unix_time(&md)),
        ..Default::default()
    };
    let mut stack = vec![dir.to_string()];
    while let Some(d) = stack.pop() {
        if cancel.load(Ordering::Relaxed) {
            break;
        }
        for e in platform::read_dir(&d) {
            if e.is_link() {
                continue;
            }
            if e.is_dir() {
                stack.push(e.path);
                continue;
            }
            m.size += e.size();
            m.files += 1;
            m.last = m.last.max(e.modified());
        }
    }
    m
}

/// Whether a time is at least `days` before `now`.
pub(crate) fn is_old(now: i64, last: i64, days: i64) -> bool {
    now - last >= days * 86400
}

struct Classify<'a> {
    opt: &'a Options,
    now: i64,
    dict: &'a Dictionary,
    dict_index: &'a HashMap<String, Resolved>,
    contains: &'a HashMap<String, Vec<String>>,
    portable_owner: &'a HashMap<String, Vec<String>>,
    matcher: &'a Matcher,
}

impl Classify<'_> {
    fn classify(&self, c: &Candidate, m: Measurement) -> Option<Finding> {
        let k = pathutil::key(&c.path);
        let res = self.dict_index.get(&k);
        if m.size < self.opt.min_size && res.is_none() {
            return None; // dictionary folders are always listed
        }
        let mut r = Finding {
            item_type: ItemType::Folder,
            path: c.path.clone(),
            area: c.area.into(),
            size: m.size,
            files: m.files,
            last_write: m.last,
            status: Status::Ignored,
            matched: String::new(),
            source: Origin::None,
            kind: String::new(),
            details: String::new(),
        };
        let old = is_old(self.now, m.last, self.opt.days);
        let mut extra = Vec::new();
        if let Some(names) = self.contains.get(&k).filter(|n| !n.is_empty()) {
            let mut names = names.clone();
            names.sort();
            extra.push(format!("contains folders of: {}", names.join(", ")));
        }

        if c.ignored {
            r.status = Status::Ignored;
        } else if let Some(res) = res {
            let e = self.dict.entry(res.entry);
            r.source = Origin::Dictionary;
            r.kind = res.kind.clone();
            if !e.notes.is_empty() {
                extra.push(e.notes.clone());
            }
            if !e.clean.is_empty() {
                extra.push(format!("cleanup: {}", e.clean));
            }
            if e.shared {
                r.status = Status::Shared;
                r.matched = e.name.clone();
            } else if e.installed {
                r.status = Status::Associated;
                r.matched = format!("{} ({})", e.name, e.detected_by);
            } else {
                r.status = Status::Orphan;
                r.matched = format!("{}: not detected as installed", e.name);
                if m.files == 0 {
                    extra.push("empty folder".into());
                } else if !old {
                    extra.push("recently modified: check that the program is not portable".into());
                }
            }
        } else {
            r.source = Origin::Heuristic;
            r.matched = self.matcher.find(&c.path).unwrap_or_default();
            r.status = if !r.matched.is_empty() {
                Status::Associated
            } else if old || m.files == 0 {
                // a folder without files and without a program is a leftover even if recent
                Status::Orphan
            } else {
                Status::Suspect
            };
            if r.matched.is_empty() && m.files == 0 {
                extra.push("empty folder".into());
            }
            if r.matched.is_empty()
                && let Some(owners) = self.portable_owner.get(&k).filter(|o| !o.is_empty())
            {
                let mut owners = owners.clone();
                owners.sort();
                r.status = Status::Associated;
                r.matched = format!("{} (executables in the folder)", owners.join(", "));
            }
            if r.matched.is_empty() && platform::is_program_area(c.area) {
                let exes = platform::find_executables(&c.path);
                if !exes.is_empty() {
                    r.status = Status::Portable;
                    extra.push(format!(
                        "contains executables ({}): maybe installed from a zip file; if you use it, add it to apps.user.toml",
                        exes.join(", ")
                    ));
                }
            }
        }
        r.details = extra.join(" · ");
        Some(r)
    }
}

pub(crate) fn push_unique(list: &mut Vec<String>, s: &str) {
    if !list.iter().any(|x| x == s) {
        list.push(s.to_string());
    }
}
