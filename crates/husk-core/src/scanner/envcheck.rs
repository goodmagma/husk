//! Environment variables to review: PATH entries, variables that point to missing paths or into
//! orphan folders, and variables set by programs that are not installed.

use std::collections::HashMap;

use crate::model::{EnvIssue, Finding, ItemType, Status};
use crate::pathutil;
use crate::platform::{self, EnvVar};

/// The dictionary entry whose folders contain a path, or that sets a variable.
#[derive(Clone, Debug)]
pub struct Owner {
    pub name: String,
    pub shared: bool,
    pub installed: bool,
}

/// How the check looks up the dictionary.
pub struct Lookup<'a> {
    /// The entry whose folders contain a path.
    pub path_owner: &'a dyn Fn(&str) -> Option<Owner>,
    /// The entry that sets a variable (`env` in the dictionary).
    pub var_owner: &'a dyn Fn(&str) -> Option<Owner>,
    /// Whether a variable is excluded (`[ignore] env`).
    pub ignored: &'a dyn Fn(&str) -> bool,
}

/// Variables of the shell or of the session, never reported.
const BUILTIN_IGNORE: &[&str] = &["_", "pwd", "oldpwd", "mail", "shlvl"];

/// The separator of list variables.
const LIST_SEP: char = if cfg!(windows) { ';' } else { ':' };

/// The variables to review:
/// - PATH: duplicated entries, missing folders, folders without executables, folders inside an
///   orphan folder. A missing or empty entry inside the folders of an installed program or of a
///   shared folder (`%USERPROFILE%\go\bin` with Go installed) is expected and not reported;
/// - any other variable whose value (or one of whose list entries, as in `PSModulePath` or
///   `CLASSPATH`) is a path: missing path, path inside an orphan folder;
/// - variables listed in the `env` of a dictionary entry that is not installed.
pub fn check_env(vars: &[EnvVar], results: &[Finding], look: &Lookup) -> Vec<EnvIssue> {
    let orphans: HashMap<String, &Finding> = results
        .iter()
        .filter(|r| r.status == Status::Orphan && r.item_type != ItemType::Files)
        .map(|r| (pathutil::key(&r.path), r))
        .collect();
    let mut seen: HashMap<String, String> = HashMap::new();
    let mut issues = Vec::new();
    for v in vars {
        let lower = v.name.to_lowercase();
        if v.value.trim().is_empty() || BUILTIN_IGNORE.contains(&lower.as_str()) || (look.ignored)(&v.name) {
            continue;
        }
        if lower == "path" {
            for entry in v.value.split(LIST_SEP) {
                if let Some(i) = check_path_entry(v, entry, &orphans, &mut seen, look) {
                    issues.push(i);
                }
            }
            continue;
        }
        let start = issues.len();
        let entries: Vec<&str> = if is_list(&v.name, &v.value) {
            v.value.split(LIST_SEP).collect()
        } else {
            vec![v.value.as_str()]
        };
        for entry in entries {
            if let Some(i) = check_value(v, entry, &orphans, look) {
                issues.push(i);
            }
        }
        if let Some(o) = (look.var_owner)(&v.name)
            && !o.shared
            && !o.installed
        {
            let note = not_installed(&o.name);
            if issues.len() == start {
                issues.push(EnvIssue {
                    scope: v.scope.clone(),
                    variable: v.name.clone(),
                    entry: v.value.clone(),
                    problem: "program not installed".into(),
                    details: note,
                    ..Default::default()
                });
            } else {
                for i in &mut issues[start..] {
                    if !i.details.contains(&note) {
                        add_detail(i, &note);
                    }
                }
            }
        }
    }
    issues
}

/// One entry of PATH.
fn check_path_entry(
    v: &EnvVar,
    entry: &str,
    orphans: &HashMap<String, &Finding>,
    seen: &mut HashMap<String, String>,
    look: &Lookup,
) -> Option<EnvIssue> {
    let entry = entry.trim().trim_matches('"');
    if entry.is_empty() {
        return None;
    }
    let full = pathutil::expand(entry);
    let k = pathutil::key(&full);
    let mut issue = new_issue(v, entry, &full);
    let is_dir = std::fs::metadata(&full).is_ok_and(|m| m.is_dir());
    if let Some(first) = seen.get(&k) {
        issue.problem = "duplicate".into();
        issue.details = format!("already in the {first} PATH");
    } else if !is_dir {
        issue.problem = "missing folder".into();
        explain_path_entry(&mut issue, &full, look);
    } else if !platform::has_programs(&full) {
        issue.problem = "no executables".into();
        if platform::read_dir(&full).is_empty() {
            issue.details = "empty folder".into();
        }
        explain_path_entry(&mut issue, &full, look);
    } else {
        inside_orphan(&mut issue, &k, orphans);
    }
    seen.entry(k).or_insert_with(|| v.scope.clone());
    (!issue.problem.is_empty()).then_some(issue)
}

/// A variable other than PATH, or one entry of a list variable. Only values that are paths are
/// checked.
fn check_value(
    v: &EnvVar,
    entry: &str,
    orphans: &HashMap<String, &Finding>,
    look: &Lookup,
) -> Option<EnvIssue> {
    let entry = entry.trim().trim_matches('"');
    if entry.is_empty() {
        return None;
    }
    let full = pathutil::expand(entry);
    if !is_absolute(&full) {
        return None;
    }
    let mut issue = new_issue(v, entry, &full);
    let target = command_path(&full);
    if !exists(target) {
        issue.problem = "missing path".into();
        if let Some(o) = (look.path_owner)(target)
            && !o.shared
            && !o.installed
        {
            add_detail(&mut issue, &not_installed(&o.name));
        }
    } else {
        inside_orphan(&mut issue, &pathutil::key(target), orphans);
    }
    (!issue.problem.is_empty()).then_some(issue)
}

/// Clears a PATH issue when the folder belongs to an installed program or a shared folder (tools
/// folders appear later, e.g. at the first `go install`), and names the program otherwise.
fn explain_path_entry(issue: &mut EnvIssue, path: &str, look: &Lookup) {
    match (look.path_owner)(path) {
        None => {}
        Some(o) if o.shared || o.installed => issue.problem.clear(),
        Some(o) => add_detail(issue, &not_installed(&o.name)),
    }
}

fn new_issue(v: &EnvVar, entry: &str, full: &str) -> EnvIssue {
    EnvIssue {
        scope: v.scope.clone(),
        variable: v.name.clone(),
        entry: entry.into(),
        expanded: full.into(),
        ..Default::default()
    }
}

fn not_installed(name: &str) -> String {
    format!("belongs to {name}, which is not installed")
}

fn add_detail(issue: &mut EnvIssue, note: &str) {
    issue.details = if issue.details.is_empty() { note.into() } else { format!("{}; {note}", issue.details) };
}

/// Marks the issue when `key` is an orphan folder or inside one.
fn inside_orphan(issue: &mut EnvIssue, key: &str, orphans: &HashMap<String, &Finding>) {
    let mut parent = Some(key.to_string());
    while let Some(p) = parent {
        if let Some(r) = orphans.get(&p) {
            issue.problem = "inside an orphan folder".into();
            let why = if r.matched.is_empty() { "likely orphan" } else { &r.matched };
            issue.details = format!("{}: {why}", r.path);
            return;
        }
        parent = pathutil::parent(&p);
    }
}

/// Whether a variable holds a list of paths: names ending in `PATH` or `_DIRS` (`PSModulePath`,
/// `PYTHONPATH`, `XDG_DATA_DIRS`) and, on Windows, any value with a `;`.
fn is_list(name: &str, value: &str) -> bool {
    let n = name.to_uppercase();
    n.ends_with("PATH") || n.ends_with("_DIRS") || (cfg!(windows) && value.contains(';'))
}

/// Whether an expanded value is an absolute path: `C:\...` or `\\server\...` on Windows, `/...`
/// elsewhere. Values with variables that could not be expanded are left out.
fn is_absolute(p: &str) -> bool {
    if p.contains('%') || p.contains("${") || p.contains('\n') {
        return false;
    }
    if cfg!(windows) {
        let b = p.as_bytes();
        (b.len() >= 3 && b[0].is_ascii_alphabetic() && b[1] == b':' && b[2] == b'\\') || p.starts_with(r"\\")
    } else {
        p.starts_with('/')
    }
}

/// The program of a command line (`C:\Tools\editor.exe -w` gives `C:\Tools\editor.exe`, also when
/// it is missing), or the value itself.
fn command_path(p: &str) -> &str {
    if exists(p) {
        return p;
    }
    // The longest prefix before a space that exists: `/usr/bin/vim -f`.
    if let Some(i) = p.match_indices(' ').map(|(i, _)| i).rfind(|&i| exists(&p[..i])) {
        return &p[..i];
    }
    let lower = p.to_lowercase();
    match lower.find(".exe ") {
        Some(i) => &p[..i + 4],
        None => p,
    }
}

/// Whether a path exists; a final `*` (as in `CLASSPATH`) stands for the folder.
fn exists(p: &str) -> bool {
    let p = p.strip_suffix('*').unwrap_or(p);
    !p.is_empty() && std::fs::metadata(p).is_ok()
}

#[cfg(test)]
mod tests {
    use std::collections::HashSet;

    use super::*;
    use crate::dictionary::Dictionary;
    use crate::model::Origin;

    #[test]
    fn issues() {
        let tmp = tempfile::tempdir().unwrap();
        let tmp = tmp.path().to_string_lossy().into_owned();
        let mkdir = |rel: &str| {
            let p = pathutil::join(&tmp, &rel.replace('/', std::path::MAIN_SEPARATOR_STR));
            std::fs::create_dir_all(&p).unwrap();
            p
        };
        let exe = if cfg!(windows) { "tool.exe" } else { "tool" };
        let add_tool = |dir: &str| {
            let p = pathutil::join(dir, exe);
            std::fs::write(&p, "x").unwrap();
            #[cfg(unix)]
            {
                use std::os::unix::fs::PermissionsExt;
                std::fs::set_permissions(&p, std::fs::Permissions::from_mode(0o755)).unwrap();
            }
        };
        let with_tool = mkdir("tools");
        add_tool(&with_tool);
        let empty = mkdir("empty");
        let orphan = mkdir("Leftover");
        let orphan_bin = mkdir("Leftover/bin");
        add_tool(&orphan_bin);
        let empty_go_pkg = mkdir("go/pkg");
        let j = |rel: &str| pathutil::join(&tmp, &rel.replace('/', std::path::MAIN_SEPARATOR_STR));

        let mut d = Dictionary::new();
        d.load(
            "test.toml",
            &format!(
                r#"
[[app]]
name = "Go"
detect.exe = ["go"]
paths = [ '{}' ]

[[app]]
name = ".NET SDK"
detect.exe = ["dotnet"]
paths = [ '{}' ]

[[shared]]
name = "User executables"
path = '{}'
"#,
                j("go"),
                j(".dot*"),
                j(".local/bin")
            ),
            "test",
        );
        assert!(d.errors.is_empty(), "{:?}", d.errors);
        d.detect(&[], &HashSet::from(["go".to_string()]));
        let owner = |p: &str| {
            d.owner(p).map(|e| Owner { name: e.name.clone(), shared: e.shared, installed: e.installed })
        };

        let var = |scope: &str, entry: &str| EnvVar {
            scope: scope.into(),
            name: "Path".into(),
            value: entry.into(),
        };
        let vars = [
            var("user", &with_tool),
            var("system", &with_tool),        // duplicate
            var("user", &empty),              // no executables, no owner
            var("user", &j("missing")),       // missing, no owner
            var("user", &j("go/bin")),        // missing, Go installed
            var("user", &empty_go_pkg),       // empty, Go installed
            var("user", &j(".dotnet/tools")), // missing, .NET not installed
            var("user", &j(".local/bin")),    // missing, shared folder
            var("user", &orphan_bin),         // inside an orphan folder
            var("user", "  "),                // blank
        ];
        let none = |_: &str| None;
        let no = |_: &str| false;
        let results = [Finding {
            item_type: ItemType::Folder,
            path: orphan.clone(),
            area: String::new(),
            size: 0,
            files: 0,
            last_write: 0,
            status: Status::Orphan,
            matched: "Leftover: not detected as installed".into(),
            source: Origin::Heuristic,
            kind: String::new(),
            details: String::new(),
        }];

        let issues =
            check_env(&vars, &results, &Lookup { path_owner: &owner, var_owner: &none, ignored: &no });
        let got: HashMap<String, &EnvIssue> = issues
            .iter()
            .map(|i| {
                let name = format!(
                    "{}/{}",
                    pathutil::base(&pathutil::dir(&i.expanded)),
                    pathutil::base(&i.expanded)
                );
                (format!("{} {name}", i.scope), i)
            })
            .collect();
        let base = pathutil::base(&tmp);
        let want = [
            (format!("system {base}/tools"), "duplicate"),
            (format!("user {base}/empty"), "no executables"),
            (format!("user {base}/missing"), "missing folder"),
            ("user .dotnet/tools".to_string(), "missing folder"),
            ("user Leftover/bin".to_string(), "inside an orphan folder"),
        ];
        for (k, problem) in &want {
            assert_eq!(got.get(k).map(|i| i.problem.as_str()), Some(*problem), "{k}: {got:?}");
        }
        assert_eq!(got.len(), want.len(), "{got:?}");
        assert_eq!(got["user .dotnet/tools"].details, "belongs to .NET SDK, which is not installed");
    }

    #[test]
    fn variables() {
        let tmp = tempfile::tempdir().unwrap();
        let tmp = tmp.path().to_string_lossy().into_owned();
        let j = |rel: &str| pathutil::join(&tmp, &rel.replace('/', std::path::MAIN_SEPARATOR_STR));
        let jdk = j("jdk-21");
        std::fs::create_dir_all(&jdk).unwrap();
        let orphan = j("Leftover");
        std::fs::create_dir_all(pathutil::join(&orphan, "lib")).unwrap();
        let sep = if cfg!(windows) { ";" } else { ":" };

        let mut d = Dictionary::new();
        d.load(
            "test.toml",
            r#"
[[app]]
name = "Java"
detect.exe = ["java"]
paths = []
env = ["JAVA_HOME"]

[[app]]
name = "Ollama"
detect.exe = ["ollama"]
env = ["OLLAMA_*"]

[ignore]
env = ["SKIP_*"]
"#,
            "test",
        );
        assert!(d.errors.is_empty(), "{:?}", d.errors);
        d.detect(&[], &HashSet::from(["java".to_string()]));
        let owner = |e: &crate::dictionary::Entry| Owner {
            name: e.name.clone(),
            shared: e.shared,
            installed: e.installed,
        };
        let path_owner = |p: &str| d.owner(p).map(owner);
        let var_owner = |n: &str| d.env_owner(n).map(owner);
        let ignored = |n: &str| d.ignores_env(n);

        let var =
            |name: &str, value: &str| EnvVar { scope: "user".into(), name: name.into(), value: value.into() };
        let vars = [
            var("JAVA_HOME", &jdk),                              // exists, Java installed
            var("JDK_HOME", &j("jdk-17")),                       // missing path
            var("OLLAMA_HOST", "127.0.0.1:11434"),               // Ollama not installed
            var("ollama_models", &j("models")),                  // missing, Ollama not installed
            var("TOOL_DIR", &pathutil::join(&orphan, "lib")),    // inside an orphan folder
            var("MYPATH", &format!("{jdk}{sep}{}", j("gone"))),  // list, one entry missing
            var("EDITOR_CMD", &format!("{jdk} --wait")),         // command line, program exists
            var("OLD_EDITOR", &format!("{} -w", j("gone.exe"))), // command line, program missing
            var("GREETING", "hello"),                            // not a path
            var("SKIP_ME", &j("nothing")),                       // ignored
            var("PWD", &j("nothing")),                           // built-in ignore
        ];
        let results = [Finding {
            item_type: ItemType::Folder,
            path: orphan.clone(),
            area: String::new(),
            size: 0,
            files: 0,
            last_write: 0,
            status: Status::Orphan,
            matched: String::new(),
            source: Origin::Heuristic,
            kind: String::new(),
            details: String::new(),
        }];
        let issues = check_env(
            &vars,
            &results,
            &Lookup { path_owner: &path_owner, var_owner: &var_owner, ignored: &ignored },
        );
        let got: Vec<(String, String, String)> =
            issues.iter().map(|i| (i.variable.clone(), i.problem.clone(), i.details.clone())).collect();
        let not_installed = "belongs to Ollama, which is not installed".to_string();
        let want = vec![
            ("JDK_HOME".into(), "missing path".into(), String::new()),
            ("OLLAMA_HOST".into(), "program not installed".into(), not_installed.clone()),
            ("ollama_models".into(), "missing path".into(), not_installed),
            ("TOOL_DIR".into(), "inside an orphan folder".into(), format!("{orphan}: likely orphan")),
            ("MYPATH".into(), "missing path".into(), String::new()),
            ("OLD_EDITOR".into(), "missing path".into(), String::new()),
        ];
        assert_eq!(got, want);
        assert_eq!(issues[4].entry, j("gone"));
    }

    #[test]
    fn command_line() {
        let tmp = tempfile::tempdir().unwrap();
        let exe = pathutil::join(&tmp.path().to_string_lossy(), "editor.exe");
        std::fs::write(&exe, "x").unwrap();
        let line = format!("{exe} -multiInst -nosession");
        assert_eq!(command_path(&line), exe);
        assert!(exists(command_path(&line)));
        assert!(is_list("PSModulePath", "x"));
        assert!(is_list("XDG_DATA_DIRS", "x"));
        assert!(!is_list("JAVA_HOME", "x"));
        assert!(!is_absolute("https://example.com"));
        assert!(!is_absolute("%NOT_SET_HUSK%\\x"));
    }

    #[test]
    fn dictionary_owner() {
        let tmp = tempfile::tempdir().unwrap();
        let root = pathutil::join(&tmp.path().to_string_lossy(), "Home");
        let mut d = Dictionary::new();
        d.load(
            "test.toml",
            &format!(
                "[[app]]\nname = \"Parent\"\npaths = [ '{root}' ]\n\n[[app]]\nname = \"Child\"\npaths = [ '{}' ]\n",
                pathutil::join(&root, "Tool*")
            ),
            "test",
        );
        let cases = [
            (pathutil::join(&pathutil::join(&root, "ToolBox"), "bin"), Some("Child")), // most specific wins
            (pathutil::join(&root, "other"), Some("Parent")),                          // ancestor
            (root.clone(), Some("Parent")),                                            // the folder itself
            (pathutil::join(&pathutil::dir(&root), "x"), None),                        // outside
        ];
        for (p, want) in cases {
            assert_eq!(d.owner(&p).map(|e| e.name.as_str()), want, "{p}");
        }
    }
}
