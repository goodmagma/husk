//! Files left behind: the files of the dictionary and the loose files of the profile folder.

use std::collections::{BTreeMap, HashSet};
use std::sync::LazyLock;

use regex::Regex;

use super::{Measurement, Options, is_old};
use crate::dictionary::{Dictionary, Entry};
use crate::model::{Finding, ItemType, Origin, Status, is_disposable_kind};
use crate::{pathutil, platform};

/// Loose files of these kinds are always listed; other loose files only when they are large.
fn junk_kind(ext: &str) -> Option<&'static str> {
    match ext.to_lowercase().as_str() {
        ".log" => Some("logs"),
        ".dmp" | ".mdmp" | ".hprof" => Some("dump"),
        ".tmp" => Some("cache"),
        _ => None,
    }
}

/// The size from which a loose file is listed.
#[cfg(not(test))]
const LARGE_FILE: u64 = 100 << 20;
#[cfg(test)]
const LARGE_FILE: u64 = 1000;

static DIGITS: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"[0-9]+").unwrap());

/// One file, or the files sharing a pattern, reported as a single row.
struct Group<'a> {
    pattern: String,
    files: Vec<String>,
    /// `None` when found by the heuristic.
    entry: Option<&'a Entry>,
    kind: String,
}

/// The files known to the dictionary and the loose files in the profile folder.
pub(super) fn scan_files(
    dict: &Dictionary,
    roots: &[platform::Root],
    opt: &Options,
    now: i64,
    ignored: &dyn Fn(&str) -> bool,
) -> Vec<Finding> {
    let mut groups = Vec::new();
    let mut known = HashSet::new();
    for g in dict.resolve_files() {
        let mut files = Vec::new();
        for f in g.files {
            known.insert(pathutil::key(&f));
            if !ignored(&f) {
                files.push(f);
            }
        }
        if !files.is_empty() {
            groups.push(Group {
                pattern: display_pattern(g.pattern, &files),
                files,
                entry: Some(dict.entry(g.entry)),
                kind: g.kind,
            });
        }
    }
    for r in roots.iter().filter(|r| r.area == "Profile") {
        groups.extend(loose_files(&r.path, &known, ignored));
    }
    groups
        .into_iter()
        .filter_map(|g| {
            let m = measure_files(&g.files);
            let area = area_of(&g.files[0], roots);
            classify_files(g, m, now, opt, area)
        })
        .collect()
}

/// The junk and large files directly inside `dir`; names that differ only in their digits
/// (`jcef_1234.log`, `jcef_5678.log`) form one group.
fn loose_files<'a>(dir: &str, known: &HashSet<String>, ignored: &dyn Fn(&str) -> bool) -> Vec<Group<'a>> {
    let mut by_key: BTreeMap<String, Group> = BTreeMap::new();
    for e in platform::read_dir(dir) {
        if !e.is_file() || platform::is_system_file(&e.name) {
            continue;
        }
        if known.contains(&pathutil::key(&e.path)) || ignored(&e.path) {
            continue;
        }
        let kind = junk_kind(pathutil::ext(&e.name));
        if kind.is_none() && e.size() < LARGE_FILE {
            continue;
        }
        let key = DIGITS.replace_all(&e.name, "*").into_owned();
        by_key
            .entry(key.clone())
            .or_insert_with(|| Group {
                pattern: pathutil::join(dir, &key),
                files: Vec::new(),
                entry: None,
                kind: kind.unwrap_or("").into(),
            })
            .files
            .push(e.path);
    }
    by_key
        .into_values()
        .map(|mut g| {
            g.pattern = display_pattern(std::mem::take(&mut g.pattern), &g.files);
            g
        })
        .collect()
}

/// A single file shows by its own name, a group by its pattern.
fn display_pattern(pattern: String, files: &[String]) -> String {
    if files.len() == 1 { files[0].clone() } else { pattern }
}

fn measure_files(files: &[String]) -> Measurement {
    let mut m = Measurement::default();
    for f in files {
        let Ok(md) = std::fs::metadata(f) else { continue };
        m.size += md.len();
        m.files += 1;
        m.last = m.last.max(platform::unix_time(&md));
    }
    m
}

fn classify_files(g: Group, m: Measurement, now: i64, opt: &Options, area: String) -> Option<Finding> {
    if g.entry.is_none() && m.size < opt.min_size {
        return None;
    }
    let mut r = Finding {
        item_type: ItemType::Files,
        path: g.pattern,
        area,
        size: m.size,
        files: m.files,
        last_write: m.last,
        status: Status::Suspect,
        matched: String::new(),
        source: Origin::Heuristic,
        kind: g.kind.clone(),
        details: String::new(),
    };
    let old = is_old(now, m.last, opt.days);
    let mut extra: Vec<String> = Vec::new();
    match g.entry {
        Some(e) => {
            r.source = Origin::Dictionary;
            let disposable = is_disposable_kind(&g.kind);
            // the notes of an entry describe its folders and settings, not its logs and dumps
            if !e.notes.is_empty() && !disposable {
                extra.push(e.notes.clone());
            }
            if disposable {
                r.status = Status::Disposable;
                r.matched = e.name.clone();
                if !e.shared {
                    r.matched.push_str(if e.installed {
                        " (installed; the files can be deleted anyway)"
                    } else {
                        ": not detected as installed"
                    });
                }
            } else if e.shared {
                r.status = Status::Shared;
                r.matched = e.name.clone();
            } else if e.installed {
                r.status = Status::Associated;
                r.matched = format!("{} ({})", e.name, e.detected_by);
            } else {
                r.status = Status::Orphan;
                r.matched = format!("{}: not detected as installed", e.name);
            }
        }
        None if !g.kind.is_empty() => {
            r.status = Status::Disposable;
            extra.push("log, dump or temporary file in the profile folder".into());
        }
        None => {
            r.status = if old { Status::Orphan } else { Status::Suspect };
            extra.push("large file in the profile folder".into());
        }
    }
    if m.size == 0 {
        extra.push("empty files".into());
    }
    r.details = extra.join(" · ");
    Some(r)
}

/// The area of the root that directly contains `path`.
fn area_of(path: &str, roots: &[platform::Root]) -> String {
    let parent = pathutil::key(&pathutil::dir(path));
    roots.iter().find(|r| pathutil::key(&r.path) == parent).map_or("Dictionary", |r| r.area).into()
}

#[cfg(test)]
mod tests {
    use std::collections::HashMap;
    use std::fs::{File, FileTimes};
    use std::time::{Duration, SystemTime};

    use super::*;

    fn write(dir: &str, name: &str, size: usize) -> String {
        let p = pathutil::join(dir, name);
        std::fs::write(&p, vec![0u8; size]).unwrap();
        p
    }

    #[test]
    fn scan_files_classifies() {
        let tmp = tempfile::tempdir().unwrap();
        let home = tmp.path().to_string_lossy().into_owned();
        write(&home, "jcef_12.log", 0);
        write(&home, "jcef_345.log", 0);
        write(&home, "java_error_in_ide.hprof", 50);
        write(&home, "crash.dmp", 10);
        let big = write(&home, "big.iso", 2000);
        write(&home, "small.txt", 10);
        write(&home, "notes.log", 5);
        write(&home, ".tool.conf.yml", 5);
        if platform::is_system_file("desktop.ini") {
            write(&home, "desktop.ini", 5000); // a large system file: never listed
        }
        let old = SystemTime::now() - Duration::from_secs(400 * 86400);
        File::options()
            .write(true)
            .open(&big)
            .unwrap()
            .set_times(FileTimes::new().set_modified(old))
            .unwrap();

        let mut d = Dictionary::new();
        let j = |n: &str| pathutil::join(&home, n);
        d.load(
            "test.toml",
            &format!(
                r#"
[[app]]
name = "IDE"
detect.exe = ["ide"]
paths = [
  {{ path = '{}', kind = "dump" }},
  {{ path = '{}', kind = "logs" }},
]

[[app]]
name = "Tool"
detect.exe = ["tool"]
paths = [ {{ path = '{}', kind = "config" }} ]
"#,
                j("java_error_in_*.hprof"),
                j("jcef_*.log"),
                j(".tool.conf.yml")
            ),
            "test",
        );
        assert!(d.errors.is_empty(), "{:?}", d.errors);
        d.detect(&[], &HashSet::from(["ide".to_string()]));

        let roots = [platform::Root::new(&home, "Profile")];
        let ignored = |p: &str| pathutil::base(p) == "notes.log";
        let results = scan_files(&d, &roots, &Options::default(), chrono::Local::now().timestamp(), &ignored);

        let got: HashMap<String, &Finding> = results.iter().map(|r| (pathutil::base(&r.path), r)).collect();
        let want = [
            ("jcef_*.log", Status::Disposable), // dictionary group, program installed
            ("java_error_in_ide.hprof", Status::Disposable), // a single file shows by name
            (".tool.conf.yml", Status::Orphan), // settings of a program not installed
            ("crash.dmp", Status::Disposable),  // heuristic: junk extension
            ("big.iso", Status::Orphan),        // heuristic: large and old
        ];
        for (name, status) in want {
            let r = got.get(name).unwrap_or_else(|| panic!("{name}: not reported"));
            assert_eq!(r.status, status, "{name}");
            assert_eq!(r.item_type, ItemType::Files);
        }
        assert_eq!(got.len(), want.len(), "{:?}", got.keys());
        let jcef = got["jcef_*.log"];
        assert_eq!(jcef.files, 2);
        assert_eq!(jcef.source, Origin::Dictionary);
        assert!(jcef.matched.contains("installed; the files can be deleted anyway"));
        let dmp = got["crash.dmp"];
        assert_eq!((dmp.kind.as_str(), dmp.source), ("dump", Origin::Heuristic));
    }

    #[test]
    fn loose_files_grouping() {
        let tmp = tempfile::tempdir().unwrap();
        let dir = tmp.path().to_string_lossy().into_owned();
        for n in ["a_1.log", "a_22.log", "b.log", "c_3.tmp"] {
            write(&dir, n, 1);
        }
        let groups = loose_files(&dir, &HashSet::new(), &|_| false);
        let names: HashMap<String, usize> =
            groups.iter().map(|g| (pathutil::base(&g.pattern), g.files.len())).collect();
        assert_eq!(names, HashMap::from([("a_*.log".into(), 2), ("b.log".into(), 1), ("c_3.tmp".into(), 1)]));
    }
}
