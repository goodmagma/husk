//! Checks on the built-in dictionaries, run by the CI on every pull request. The rules are
//! described in CONTRIBUTING.md: keep the lists below in step with it.

use std::collections::HashSet;
use std::sync::LazyLock;

use husk_core::dictionary::{Dictionary, builtin};
use husk_core::wildcard;
use regex::Regex;
use toml::{Table, Value};

const ENTRY_KEYS: &[&str] =
    &["name", "category", "detect", "path", "paths", "env", "kind", "notes", "used_by", "clean"];
const DETECT_KEYS: &[&str] = &["names", "exe", "files"];
const PATH_KEYS: &[&str] = &["path", "kind"];
const KINDS: &[&str] = &["app", "cache", "config", "data", "dump", "logs", "models"];
const CATEGORIES: &[&str] =
    &["ai", "browser", "communication", "development", "driver", "games", "multimedia", "utilities"];

/// A user name written in the path instead of a variable or `~`.
static PERSONAL: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"(?i)^([a-z]:\\users\\|/home/|/users/|/root/)").unwrap());
/// A variable name in `env`, with wildcards.
static ENV_NAME: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"^[A-Za-z_*?][A-Za-z0-9_*?]*$").unwrap());
static WIN_VAR: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"%[A-Za-z0-9_()]+%").unwrap());
static UNIX_VAR: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"\$\{?[A-Za-z_]").unwrap());

#[test]
fn builtin_dictionaries() {
    let mut failures = Vec::new();
    for os in ["windows", "linux", "macos"] {
        let (name, data) = builtin(os);
        let mut d = Dictionary::new();
        d.load(name, data, "built-in");
        failures.extend(d.errors.iter().cloned());

        let table: Table = data.parse().unwrap_or_else(|e| panic!("{name}: {e}"));
        let mut seen = HashSet::new();
        for (section, shared) in [("app", false), ("shared", true)] {
            let items = table.get(section).and_then(Value::as_array).cloned().unwrap_or_default();
            for (i, item) in items.iter().enumerate() {
                let item = item.as_table().expect("entries are tables");
                let entry_name = item.get("name").and_then(Value::as_str).unwrap_or("");
                let place = if entry_name.is_empty() {
                    format!("{name} [[{section}]] #{}", i + 1)
                } else {
                    format!("{name} [[{section}]] {entry_name}")
                };
                for msg in check_entry(item, shared, os) {
                    failures.push(format!("{place}: {msg}"));
                }
                let key = entry_name.to_lowercase();
                if !key.is_empty() && !seen.insert(key) {
                    failures.push(format!("{place}: duplicate name (merge the two entries)"));
                }
            }
        }
    }
    assert!(failures.is_empty(), "\n{}", failures.join("\n"));
}

fn sorted(list: &[&str]) -> String {
    let mut v = list.to_vec();
    v.sort();
    v.join(", ")
}

/// The problems of one dictionary entry.
fn check_entry(m: &Table, shared: bool, os: &str) -> Vec<String> {
    let mut errs = Vec::new();
    for k in m.keys() {
        if !ENTRY_KEYS.contains(&k.as_str()) {
            errs.push(format!("unknown key \"{k}\""));
        }
    }
    if m.get("name").and_then(Value::as_str).is_none_or(|s| s.trim().is_empty()) {
        errs.push("missing name".into());
    }

    if shared {
        if m.contains_key("detect") {
            errs.push("[[shared]] entries have no detect rules".into());
        }
        if m.get("used_by").and_then(Value::as_str).is_none_or(str::is_empty) {
            errs.push("missing used_by (which programs use this folder)".into());
        }
    } else {
        let cat = m.get("category").and_then(Value::as_str).unwrap_or("");
        if !CATEGORIES.contains(&cat) {
            errs.push(format!("category \"{cat}\" is not one of {}", sorted(CATEGORIES)));
        }
        let det = m.get("detect").and_then(Value::as_table).cloned().unwrap_or_default();
        if det.is_empty() {
            errs.push(
                "missing detect rules (names, exe or files): without them the program is never detected as installed"
                    .into(),
            );
        }
        for (k, v) in &det {
            if !DETECT_KEYS.contains(&k.as_str()) {
                errs.push(format!("unknown key detect.{k}"));
            }
            let Some(list) = v.as_array().filter(|l| !l.is_empty()) else {
                errs.push(format!("detect.{k} must be a non-empty list of strings"));
                continue;
            };
            for it in list {
                let Some(s) = it.as_str().filter(|s| !s.is_empty()) else {
                    errs.push(format!("detect.{k} contains an empty or non-string item"));
                    continue;
                };
                if !wildcard::valid(&s.to_lowercase()) {
                    errs.push(format!("detect.{k}: invalid pattern \"{s}\""));
                }
                if k == "files" {
                    errs.extend(check_path(s, os));
                }
            }
        }
    }

    if let Some(v) = m.get("env") {
        match v.as_array().filter(|l| !l.is_empty()) {
            None => errs.push("env must be a non-empty list of strings".into()),
            Some(list) => {
                for it in list {
                    match it.as_str() {
                        Some(s) if ENV_NAME.is_match(s) => {}
                        _ => errs.push(format!("env: invalid variable name {it}")),
                    }
                }
            }
        }
    }

    let def_kind = m.get("kind").and_then(Value::as_str);
    if let Some(k) = def_kind
        && !KINDS.contains(&k)
    {
        errs.push(format!("kind \"{k}\" is not one of {}", sorted(KINDS)));
    }
    let mut paths = Vec::new();
    if let Some(p) = m.get("path").and_then(Value::as_str) {
        paths.push(p.to_string());
        if def_kind.is_none() {
            errs.push(format!("path \"{p}\" has no kind"));
        }
    }
    match m.get("paths") {
        None => {}
        Some(Value::Array(list)) => {
            for it in list {
                match it {
                    Value::String(p) => {
                        paths.push(p.clone());
                        if def_kind.is_none() {
                            errs.push(format!("path \"{p}\" has no kind"));
                        }
                    }
                    Value::Table(t) => {
                        for k in t.keys() {
                            if !PATH_KEYS.contains(&k.as_str()) {
                                errs.push(format!("unknown key \"{k}\" in paths"));
                            }
                        }
                        let Some(p) = t.get("path").and_then(Value::as_str).filter(|p| !p.is_empty()) else {
                            errs.push("paths item without path".into());
                            continue;
                        };
                        paths.push(p.to_string());
                        let kind = t.get("kind").and_then(Value::as_str).or(def_kind).unwrap_or("");
                        if !KINDS.contains(&kind) {
                            errs.push(format!(
                                "path \"{p}\": kind \"{kind}\" is not one of {}",
                                sorted(KINDS)
                            ));
                        }
                    }
                    _ => errs.push("paths item must be a string or { path = '...', kind = \"...\" }".into()),
                }
            }
        }
        Some(_) => errs.push("paths must be a list".into()),
    }
    if paths.is_empty() {
        errs.push("no path or paths".into());
    }
    for p in &paths {
        errs.extend(check_path(p, os));
    }
    errs
}

/// Checks a path written in the dictionary of a system.
fn check_path(p: &str, os: &str) -> Vec<String> {
    let mut errs = Vec::new();
    if p.trim() != p {
        errs.push(format!("path \"{p}\" has leading or trailing spaces"));
    }
    if PERSONAL.is_match(p) {
        errs.push(format!("path \"{p}\" contains a user name: use a variable (%USERPROFILE%, ~)"));
    }
    if os == "windows" {
        if UNIX_VAR.is_match(p) || p.starts_with('~') {
            errs.push(format!("path \"{p}\": use %VARIABLES% on Windows, not $VAR or ~"));
        }
        if p.contains('/') {
            errs.push(format!("path \"{p}\": use \\ on Windows"));
        }
        if !WIN_VAR.is_match(p) {
            errs.push(format!("path \"{p}\" must start from a variable (%USERPROFILE%, %APPDATA%, ...)"));
        }
    } else {
        if WIN_VAR.is_match(p) || p.contains('\\') {
            errs.push(format!("path \"{p}\": use ~ or $VARIABLES and / on {os}"));
        }
        if !p.starts_with("~/") && !p.starts_with('/') && !p.starts_with('$') {
            errs.push(format!("path \"{p}\" must start with ~/, / or a $VARIABLE"));
        }
    }
    if !wildcard::valid(p) {
        errs.push(format!("path \"{p}\": invalid wildcard pattern"));
    }
    errs
}

#[test]
fn check_entry_finds_problems() {
    let bad: Table = r#"
name = "Foo"
category = "tools"
detct = {}
paths = [
  { path = 'C:\Users\mario\.foo', kind = "stuff" },
  { path = '~/.foo', kind = "cache" },
]
env = ["FOO_HOME", "FOO HOME"]
"#
    .parse()
    .unwrap();
    let errs = check_entry(&bad, false, "windows");
    for want in [
        "unknown key \"detct\"",
        "category \"tools\"",
        "missing detect",
        "contains a user name",
        "kind \"stuff\"",
        "not $VAR or ~",
        "env: invalid variable name \"FOO HOME\"",
    ] {
        assert!(errs.iter().any(|e| e.contains(want)), "expected an error containing {want:?}, got {errs:?}");
    }

    let good: Table = r#"
name = "Foo"
category = "utilities"
detect.names = ["Foo*"]
paths = [ { path = '%APPDATA%\Foo', kind = "config" } ]
env = ["FOO_HOME", "FOO_*"]
"#
    .parse()
    .unwrap();
    assert!(check_entry(&good, false, "windows").is_empty());
}
