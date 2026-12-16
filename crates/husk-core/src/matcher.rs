//! Compares folder names with the installed programs.

use std::collections::HashMap;
use std::sync::LazyLock;

use regex::Regex;

use crate::model::Evidence;
use crate::pathutil;

static NON_ALNUM: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"[^a-z0-9]+").unwrap());
static VERSION_TAIL: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"\s+v?[0-9]+(\.[0-9]+)+.*$").unwrap());
static PARENS: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"\(.*?\)|\[.*?\]").unwrap());
static COMPANY: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(
        r"(?i)\b(inc|corp|corporation|ltd|llc|gmbh|s\.?r\.?l|s\.?p\.?a|co|company|limited|technologies|b\.?v)\b\.?",
    )
    .unwrap()
});
static UPDATER_TAIL: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"(?i)[-_. ]?updater$").unwrap());

/// Words too common for a similarity match.
const GENERIC_KEYS: &[&str] = &[
    "update",
    "updater",
    "setup",
    "install",
    "installer",
    "uninstall",
    "helper",
    "service",
    "launcher",
    "desktop",
    "tools",
    "common",
    "shared",
    "runtime",
    "client",
    "server",
    "cache",
    "config",
    "local",
    "data",
    "files",
    "program",
    "programs",
    "python",
    "scripts",
    "bin",
    "lib",
    "share",
    "app",
    "apps",
];

/// A normalized folder name and another key to look up.
const ALIASES: &[(&str, &str)] = &[
    ("vscode", "visualstudiocode"),
    ("code", "visualstudiocode"),
    ("nuget", "visualstudio"),
    ("vs", "visualstudio"),
    ("msplaywright", "playwright"),
    ("ipython", "python"),
    ("jupyter", "python"),
    ("pip", "python"),
    ("npm", "nodejs"),
    ("npmcache", "nodejs"),
    ("gnupg", "gpg"),
];

/// A name reduced to lowercase letters and digits.
pub fn norm(s: &str) -> String {
    NON_ALNUM.replace_all(&s.to_lowercase(), "").into_owned()
}

/// The words of a name: `MongoDBCompass` gives `mongo dbcompass`, `aider-desk` gives `aider desk`.
pub fn tokens(s: &str) -> Vec<String> {
    let mut spaced = String::with_capacity(s.len() + 8);
    let mut prev_lower = false;
    for c in s.chars() {
        if c.is_uppercase() && prev_lower {
            spaced.push(' ');
        }
        prev_lower = c.is_lowercase();
        spaced.push(c);
    }
    NON_ALNUM.split(&spaced.to_lowercase()).filter(|t| !t.is_empty()).map(str::to_string).collect()
}

/// Whether `needle` equals consecutive words of `toks`, or, when at least 8 characters long, the
/// start of a word.
pub fn aligned(needle: &str, toks: &[String]) -> bool {
    for i in 0..toks.len() {
        if needle.len() >= 8 && toks[i].starts_with(needle) {
            return true;
        }
        let mut acc = String::new();
        for t in &toks[i..] {
            acc.push_str(t);
            if acc == needle {
                return true;
            }
            if acc.len() >= needle.len() {
                break;
            }
        }
    }
    false
}

struct FuzzyKey {
    key: String,
    toks: Vec<String>,
    label: String,
}

/// Links a folder to evidence of an installed program.
#[derive(Default)]
pub struct Matcher {
    exact: HashMap<String, String>,
    keys: Vec<FuzzyKey>,
    locations: Vec<(String, String)>,
}

impl Matcher {
    pub fn new() -> Self {
        Self::default()
    }

    fn add_key(&mut self, raw: &str, label: &str, fuzzy: bool) {
        let k = norm(raw);
        if k.len() < 3 {
            return;
        }
        self.exact.entry(k.clone()).or_insert_with(|| label.to_string());
        if fuzzy && !GENERIC_KEYS.contains(&k.as_str()) {
            self.keys.push(FuzzyKey { key: k, toks: tokens(raw), label: label.to_string() });
        }
    }

    /// Records a piece of evidence.
    pub fn add(&mut self, ev: &Evidence) {
        if ev.dict_only {
            return;
        }
        let label = format!("{} [{}]", ev.name, ev.source);
        let fuzzy = !ev.exact_only;
        let base = VERSION_TAIL.replace_all(&ev.name, "").into_owned();
        let no_parens = PARENS.replace_all(&base, "").into_owned();
        let mut seen: Vec<&str> = Vec::new();
        for raw in [ev.name.as_str(), base.as_str(), no_parens.as_str()] {
            if !seen.contains(&raw) {
                seen.push(raw);
                self.add_key(raw, &label, fuzzy);
            }
        }
        if !ev.publisher.is_empty() {
            let publisher = COMPANY.replace_all(&ev.publisher, "").into_owned();
            let label = format!("{} [{}, publisher: {}]", ev.name, ev.source, ev.publisher);
            self.add_key(&publisher, &label, true);
        }
        let loc = ev.location.trim().trim_matches('"');
        if loc.len() > 3 && pathutil::is_abs(loc) {
            self.locations.push((pathutil::key(loc), format!("{} [{}, path]", ev.name, ev.source)));
            self.add_key(&pathutil::base(&pathutil::clean(loc)), &label, true);
        }
    }

    /// The program the folder belongs to, and how it was found; `None` when there is none.
    pub fn find(&self, folder: &str) -> Option<String> {
        let f = pathutil::key(folder);
        if let Some((_, label)) = self.locations.iter().find(|(loc, _)| pathutil::is_under(loc, &f)) {
            return Some(label.clone());
        }

        let base = pathutil::base(folder);
        let name = UPDATER_TAIL.replace_all(base.trim_start_matches('.'), "").into_owned();
        let name = name.strip_suffix(".app").unwrap_or(&name);
        let n = norm(name);
        if n.len() < 3 {
            return None;
        }
        let mut targets = vec![n.clone()];
        if let Some((_, alias)) = ALIASES.iter().find(|(k, _)| *k == n) {
            targets.push(alias.to_string());
        }
        if let Some(label) = targets.iter().find_map(|t| self.exact.get(t)) {
            return Some(label.clone());
        }
        let folder_toks = tokens(name);
        for t in &targets {
            let t_toks = if *t == n { folder_toks.clone() } else { vec![t.clone()] };
            for k in &self.keys {
                if (k.key.len() >= 5 && aligned(&k.key, &t_toks)) || (t.len() >= 5 && aligned(t, &k.toks)) {
                    return Some(format!("{} (similar to '{}')", k.label, k.key));
                }
            }
        }
        None
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn toks(s: &str) -> Vec<String> {
        tokens(s)
    }

    #[test]
    fn words() {
        assert_eq!(toks("MongoDBCompass"), ["mongo", "dbcompass"]);
        assert_eq!(toks("aider-desk"), ["aider", "desk"]);
        assert_eq!(norm("Visual Studio Code"), "visualstudiocode");
    }

    #[test]
    fn alignment() {
        assert!(aligned("aiderdesk", &toks("aider-desk")));
        assert!(aligned("mongo", &toks("MongoDBCompass")));
        assert!(!aligned("ongo", &toks("MongoDBCompass")));
        // 8 letters or more: the start of a word is enough
        assert!(aligned("dbcompas", &toks("MongoDBCompass")));
    }

    #[test]
    fn find_by_name_alias_and_location() {
        let mut m = Matcher::new();
        m.add(&Evidence::new("Microsoft Visual Studio Code (User) 1.95.0", "registry"));
        m.add(&Evidence::new("Ollama", "registry"));
        m.add(&Evidence::new("Winhance", "running").exact_only());
        m.add(&Evidence::new("Portable", "executables").dict_only());
        assert_eq!(m.find("/x/Ollama").as_deref(), Some("Ollama [registry]"));
        assert_eq!(m.find("/x/ollama-updater").as_deref(), Some("Ollama [registry]"));
        assert!(m.find("/x/.vscode").unwrap().contains("Visual Studio Code"));
        assert_eq!(m.find("/x/Winhance").as_deref(), Some("Winhance [running]"));
        assert_eq!(m.find("/x/WinhanceData"), None, "exact-only evidence is not used for similarity");
        assert_eq!(m.find("/x/Portable"), None, "dictionary-only evidence is ignored");
        assert_eq!(m.find("/x/mc"), None, "names under 3 characters are not compared");
    }

    #[test]
    fn find_publisher() {
        let mut m = Matcher::new();
        m.add(&Evidence::new("Studio One", "registry").publisher("PreSonus Software Ltd"));
        assert_eq!(
            m.find("/x/PreSonus").as_deref(),
            Some("Studio One [registry, publisher: PreSonus Software Ltd] (similar to 'presonussoftware')")
        );
    }
}
