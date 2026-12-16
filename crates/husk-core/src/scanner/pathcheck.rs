//! Entries of the PATH variable to review.

use std::collections::HashMap;

use crate::model::{Finding, ItemType, PathIssue, Status};
use crate::pathutil;
use crate::platform::{self, PathVar};

/// The dictionary entry whose folders contain a path.
#[derive(Clone, Debug)]
pub struct Owner {
    pub name: String,
    pub shared: bool,
    pub installed: bool,
}

/// The PATH entries that are duplicated, missing, without executables or inside an orphan
/// folder. `owner` finds the dictionary entry a path belongs to: a missing or empty entry inside
/// the folders of an installed program or of a shared folder (`%USERPROFILE%\go\bin` with Go
/// installed) is expected and not reported.
pub fn check_path(
    vars: &[PathVar],
    results: &[Finding],
    owner: &dyn Fn(&str) -> Option<Owner>,
) -> Vec<PathIssue> {
    let orphans: HashMap<String, &Finding> = results
        .iter()
        .filter(|r| r.status == Status::Orphan && r.item_type != ItemType::Files)
        .map(|r| (pathutil::key(&r.path), r))
        .collect();
    let mut seen: HashMap<String, String> = HashMap::new();
    let mut issues = Vec::new();
    for v in vars {
        let entry = v.entry.trim().trim_matches('"');
        if entry.is_empty() {
            continue;
        }
        let full = pathutil::expand(entry);
        let k = pathutil::key(&full);
        let mut issue = PathIssue {
            scope: v.scope.clone(),
            entry: entry.into(),
            expanded: full.clone(),
            ..Default::default()
        };
        let is_dir = std::fs::metadata(&full).is_ok_and(|m| m.is_dir());
        if let Some(first) = seen.get(&k) {
            issue.problem = "duplicate".into();
            issue.details = format!("already in the {first} PATH");
        } else if !is_dir {
            issue.problem = "missing folder".into();
            explain_owner(&mut issue, &full, owner);
        } else if !platform::has_programs(&full) {
            issue.problem = "no executables".into();
            if platform::read_dir(&full).is_empty() {
                issue.details = "empty folder".into();
            }
            explain_owner(&mut issue, &full, owner);
        } else {
            let mut parent = Some(k.clone());
            while let Some(p) = parent {
                if let Some(r) = orphans.get(&p) {
                    issue.problem = "inside an orphan folder".into();
                    let why = if r.matched.is_empty() { "likely orphan" } else { &r.matched };
                    issue.details = format!("{}: {why}", r.path);
                    break;
                }
                parent = pathutil::parent(&p);
            }
        }
        seen.entry(k).or_insert_with(|| v.scope.clone());
        if !issue.problem.is_empty() {
            issues.push(issue);
        }
    }
    issues
}

/// Clears the issue when the folder belongs to an installed program or a shared folder (tools
/// folders appear later, e.g. at the first `go install`), and names the program otherwise.
fn explain_owner(issue: &mut PathIssue, path: &str, owner: &dyn Fn(&str) -> Option<Owner>) {
    match owner(path) {
        None => {}
        Some(o) if o.shared || o.installed => issue.problem.clear(),
        Some(o) => {
            let note = format!("belongs to {}, which is not installed", o.name);
            issue.details =
                if issue.details.is_empty() { note } else { format!("{}; {note}", issue.details) };
        }
    }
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

        let var = |scope: &str, entry: &str| PathVar { scope: scope.into(), entry: entry.into() };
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

        let issues = check_path(&vars, &results, &owner);
        let got: HashMap<String, &PathIssue> = issues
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
