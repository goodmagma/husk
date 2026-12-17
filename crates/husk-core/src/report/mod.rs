//! The results of a scan as files: HTML page, CSV tables and dictionary suggestions; and as text
//! (see `text`).

use std::fmt::Write as _;
use std::io;
use std::path::Path;

use chrono::{Local, TimeZone};
use serde::Serialize;

use crate::model::{EnvIssue, Finding, ItemType, Origin, Status, kind_label};
use crate::pathutil;
use crate::scanner::Report;

mod text;

pub use text::{TextOptions, parse_statuses, write_file_list, write_text};

const TEMPLATE: &str = include_str!("template.html");

/// The files written by [`write`].
#[derive(Clone, Debug, Default, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Files {
    /// The folder of this scan.
    pub dir: String,
    pub html: String,
    pub csv: String,
    pub programs: String,
    pub env: String,
    /// Empty when there are no suggestions.
    pub suggestions: String,
    pub suggest_n: usize,
}

/// The default parent folder of the report files: the temporary folder of the system. Each scan
/// writes its files in a `husk_<date>_<time>` subfolder.
pub fn default_dir() -> String {
    std::env::temp_dir().to_string_lossy().trim_end_matches(['\\', '/']).to_string()
}

/// Saves every report file in a new folder `husk_<date>_<time>` inside `parent`.
pub fn write(rep: &Report, parent: &str, version: &str) -> io::Result<Files> {
    std::fs::create_dir_all(parent)?;
    let stamp =
        local(rep.started).map_or_else(|| "unknown".into(), |t| t.format("%Y%m%d_%H%M%S").to_string());
    let dir = new_run_dir(parent, &format!("husk_{stamp}"))?;
    let j = |name: &str| pathutil::join(&dir, name);
    let mut f = Files {
        html: j("husk_report.html"),
        csv: j("husk_report.csv"),
        programs: j("husk_programs.csv"),
        env: j("husk_env.csv"),
        suggestions: j("husk_suggestions.toml"),
        dir: dir.clone(),
        suggest_n: 0,
    };
    std::fs::write(&f.html, html(rep, version))?;
    write_csv(&f.csv, &result_rows(&rep.results))?;
    write_csv(&f.programs, &program_rows(rep))?;
    write_csv(&f.env, &env_rows(&rep.env_issues))?;
    let (text, n) = suggestions(&rep.results);
    f.suggest_n = n;
    if n == 0 {
        f.suggestions.clear();
    } else {
        std::fs::write(&f.suggestions, text)?;
    }
    Ok(f)
}

/// Creates `parent/name`, or `parent/name_2`, `name_3`... when it exists.
fn new_run_dir(parent: &str, name: &str) -> io::Result<String> {
    for i in 1.. {
        let mut dir = pathutil::join(parent, name);
        if i > 1 {
            dir = format!("{dir}_{i}");
        }
        match std::fs::create_dir(&dir) {
            Ok(()) => return Ok(dir),
            Err(e) if e.kind() == io::ErrorKind::AlreadyExists && i < 100 => {}
            Err(e) => return Err(e),
        }
    }
    unreachable!()
}

fn local(ts: i64) -> Option<chrono::DateTime<Local>> {
    Local.timestamp_opt(ts, 0).single()
}

/// A size in bytes: `1.5 MB`.
pub fn fmt_size(b: u64) -> String {
    const UNITS: [&str; 5] = ["B", "KB", "MB", "GB", "TB"];
    let mut v = b as f64;
    for (i, u) in UNITS.iter().enumerate() {
        if v < 1024.0 || i == UNITS.len() - 1 {
            return if i == 0 { format!("{b} B") } else { format!("{v:.1} {u}") };
        }
        v /= 1024.0;
    }
    unreachable!()
}

/// A Unix time as `yyyy-mm-dd`, `-` when unknown.
pub fn fmt_date(ts: i64) -> String {
    if ts == 0 {
        return "-".into();
    }
    local(ts).map_or_else(|| "-".into(), |t| t.format("%Y-%m-%d").to_string())
}

/// An integer with a comma as thousands separator.
pub fn fmt_int(n: u64) -> String {
    let s = n.to_string();
    let mut out = String::with_capacity(s.len() + s.len() / 3);
    for (i, c) in s.chars().enumerate() {
        if i > 0 && (s.len() - i).is_multiple_of(3) {
            out.push(',');
        }
        out.push(c);
    }
    out
}

fn file_count(n: u64) -> String {
    if n == 1 { "1 file".into() } else { format!("{} files", fmt_int(n)) }
}

/// The scan in one line.
pub fn subtitle(rep: &Report) -> String {
    let when = local(rep.started).map_or_else(String::new, |t| t.format("%Y-%m-%d %H:%M").to_string());
    let mut s = format!(
        "Generated {when} · {} pieces of evidence of installed programs · dictionary: {} entries, {} programs detected · orphan (heuristic) = no match and no changes for {} days",
        rep.evidence.len(),
        rep.dictionary.len(),
        rep.installed,
        rep.options.days
    );
    if rep.options.min_size > 0 {
        s += &format!(" · heuristic above {}", fmt_size(rep.options.min_size));
    }
    s
}

/// Escapes text for HTML, as Go's `html.EscapeString`.
pub fn escape(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    for c in s.chars() {
        match c {
            '<' => out.push_str("&lt;"),
            '>' => out.push_str("&gt;"),
            '&' => out.push_str("&amp;"),
            '\'' => out.push_str("&#39;"),
            '"' => out.push_str("&#34;"),
            c => out.push(c),
        }
    }
    out
}

/// A local path as a `file://` URL.
pub fn file_url(p: &str) -> String {
    let mut p = p.replace('\\', "/");
    if !p.starts_with('/') {
        p.insert(0, '/');
    }
    let mut out = String::from("file://");
    for b in p.bytes() {
        if b.is_ascii_alphanumeric() || b"-_.~$&+,/:;=@".contains(&b) {
            out.push(b as char);
        } else {
            let _ = write!(out, "%{b:02X}");
        }
    }
    out
}

/// The report as a page with no other files.
pub fn html(rep: &Report, version: &str) -> String {
    let e = escape;
    let mut cards = String::new();
    for s in Status::ALL {
        if s == Status::Ignored && !rep.options.all {
            continue;
        }
        let items: Vec<&Finding> = rep.results.iter().filter(|r| r.status == s).collect();
        let size: u64 = items.iter().map(|r| r.size).sum();
        let _ = write!(
            cards,
            r#"<div class="card {}"><div class="n">{}</div><div>{}: {}</div></div>"#,
            s.as_str(),
            fmt_size(size),
            e(s.label()),
            items.len()
        );
    }

    let mut rows = String::new();
    for r in &rep.results {
        let mut kind_html = e(kind_label(&r.kind));
        if r.kind == "data" {
            kind_html = format!(r#"<span class="warn">{kind_html}</span>"#);
        }
        let (link, mut path_note) = (r.path.clone(), e(&r.area));
        let link = if r.item_type == ItemType::Files {
            path_note += &format!(" · {}", file_count(r.files));
            pathutil::dir(&link)
        } else {
            link
        };
        let mut details = e(&r.matched);
        if !r.details.is_empty() {
            details += &format!(r#"<div class="small">{}</div>"#, e(&r.details));
        }
        let _ = writeln!(
            rows,
            r#"<tr data-s="{st}" data-b="{size}"><td><span class="tag {st}">{label}</span></td><td class="src-{src}">{src}</td><td>{kind_html}</td><td class="path"><a href="{href}">{path}</a><div class="small">{path_note}</div></td><td class="num" data-v="{size}">{fsize}</td><td class="num" data-v="{files}">{ffiles}</td><td data-v="{last}">{date}</td><td>{details}</td></tr>"#,
            st = r.status.as_str(),
            size = r.size,
            label = e(r.status.label()),
            src = r.source.as_str(),
            href = e(&file_url(&link)),
            path = e(&r.path),
            fsize = fmt_size(r.size),
            files = r.files,
            ffiles = fmt_int(r.files),
            last = r.last_write,
            date = fmt_date(r.last_write),
        );
    }

    TEMPLATE
        .replace("__VERSION__", &e(version))
        .replace("__SUBTITLE__", &e(&subtitle(rep)))
        .replace("__CARDS__", &cards)
        .replace("__ROWS__", &rows)
        .replace("__ENV__", &env_section(&rep.env_issues))
}

fn env_section(issues: &[EnvIssue]) -> String {
    let e = escape;
    let head = r#"<h2>Environment variables to review</h2><div class="sub">PATH entries that point to missing folders, folders without executables or orphan folders, and duplicated entries; variables that point to missing paths or orphan folders; variables of programs that are not installed.</div>"#;
    if issues.is_empty() {
        return format!("{head}<p>No problems found.</p>");
    }
    let mut rows = String::new();
    for i in issues {
        let expanded = if !i.expanded.is_empty() && i.expanded != i.entry {
            format!(r#"<div class="small">{}</div>"#, e(&i.expanded))
        } else {
            String::new()
        };
        let _ = writeln!(
            rows,
            r#"<tr><td>{} <span class="small">{}</span></td><td><span class="tag orphan">{}</span></td><td class="path">{}{expanded}</td><td class="small">{}</td></tr>"#,
            e(&i.variable),
            e(&i.scope),
            e(&i.problem),
            e(&i.entry),
            e(&i.details)
        );
    }
    format!(
        r#"{head}<div class="wrap"><table id="env"><thead><tr><th>Variable</th><th>Problem</th><th>Value</th><th>Details</th></tr></thead><tbody>{rows}</tbody></table></div>"#
    )
}

/// A CSV field, quoted when needed, as Go's `encoding/csv`.
fn csv_field(f: &str) -> String {
    let needs =
        f == r"\." || f.contains([',', '"', '\r', '\n']) || f.chars().next().is_some_and(char::is_whitespace);
    if needs { format!("\"{}\"", f.replace('"', "\"\"")) } else { f.to_string() }
}

/// Writes a CSV file with a byte-order mark, which lets Excel detect UTF-8.
fn write_csv(file: &str, rows: &[Vec<String>]) -> io::Result<()> {
    let mut out = String::from("\u{feff}");
    for row in rows {
        let fields: Vec<String> = row.iter().map(|f| csv_field(f)).collect();
        out.push_str(&fields.join(","));
        out.push('\n');
    }
    std::fs::write(Path::new(file), out)
}

fn result_rows(results: &[Finding]) -> Vec<Vec<String>> {
    let mut rows = vec![
        [
            "Status",
            "Type",
            "Source",
            "Content",
            "Area",
            "Path",
            "Bytes",
            "Size",
            "Files",
            "LastModified",
            "Match",
            "Details",
        ]
        .map(String::from)
        .to_vec(),
    ];
    for r in results {
        let last = if r.last_write == 0 {
            String::new()
        } else {
            local(r.last_write).map_or_else(String::new, |t| t.format("%Y-%m-%d %H:%M").to_string())
        };
        rows.push(vec![
            r.status.label().into(),
            r.item_type.as_str().into(),
            r.source.as_str().into(),
            kind_label(&r.kind).into(),
            r.area.clone(),
            r.path.clone(),
            r.size.to_string(),
            fmt_size(r.size),
            r.files.to_string(),
            last,
            r.matched.clone(),
            r.details.clone(),
        ]);
    }
    rows
}

fn program_rows(rep: &Report) -> Vec<Vec<String>> {
    let mut rows = vec![["Name", "Source", "Publisher", "Location"].map(String::from).to_vec()];
    let mut ev: Vec<_> = rep.evidence.iter().collect();
    ev.sort_by(|a, b| {
        a.source.cmp(&b.source).then_with(|| a.name.to_lowercase().cmp(&b.name.to_lowercase()))
    });
    for e in ev {
        rows.push(vec![e.name.clone(), e.source.clone(), e.publisher.clone(), e.location.clone()]);
    }
    rows.push(Vec::new());
    rows.push(["Dictionary entry", "Origin", "Installed", "Detected by"].map(String::from).to_vec());
    let mut entries: Vec<_> = rep.dictionary.entries().iter().filter(|e| !e.shared).collect();
    entries.sort_by_key(|e| e.name.to_lowercase());
    for e in entries {
        let inst = if e.installed { "yes" } else { "no" };
        rows.push(vec![e.name.clone(), e.origin.clone(), inst.into(), e.detected_by.clone()]);
    }
    rows
}

fn env_rows(issues: &[EnvIssue]) -> Vec<Vec<String>> {
    let mut rows =
        vec![["Variable", "Scope", "Value", "Path", "Problem", "Details"].map(String::from).to_vec()];
    for i in issues {
        rows.push(vec![
            i.variable.clone(),
            i.scope.clone(),
            i.entry.clone(),
            i.expanded.clone(),
            i.problem.clone(),
            i.details.clone(),
        ]);
    }
    rows
}

/// A string in TOML basic quotes, as Go's `%q` for plain text.
fn quote(s: &str) -> String {
    serde_json::to_string(s).unwrap_or_default()
}

/// Entries proposed for `apps.user.toml`: the folders found only by the heuristic. Returns the
/// text and how many there are.
pub fn suggestions(results: &[Finding]) -> (String, usize) {
    let mut b = String::from(
        "# Folders found only by the heuristic: candidates for apps.user.toml.\n# Check which program they belong to, fill in the fields and uncomment.\n\n",
    );
    let mut n = 0;
    for r in results {
        if r.source != Origin::Heuristic
            || r.item_type == ItemType::Files
            || !matches!(r.status, Status::Orphan | Status::Suspect | Status::Portable)
        {
            continue;
        }
        n += 1;
        let base = pathutil::base(&r.path);
        let name = base.trim_start_matches('.');
        let _ = writeln!(
            b,
            "# {} - last modified {} - {}",
            fmt_size(r.size),
            fmt_date(r.last_write),
            r.status.label()
        );
        b.push_str("# [[app]]\n");
        let _ = writeln!(b, "# name = {}", quote(name));
        b.push_str("# category = \"\"\n");
        let _ = writeln!(b, "# detect.names = [{}]", quote(&format!("{name}*")));
        let _ = writeln!(b, "# detect.exe = [{}]", quote(&name.to_lowercase()));
        let _ =
            writeln!(b, "# paths = [ {{ path = '{}', kind = \"cache\" }} ]\n", pathutil::unexpand(&r.path));
    }
    (b, n)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn run_dirs() {
        let tmp = tempfile::tempdir().unwrap();
        let parent = tmp.path().to_string_lossy().into_owned();
        for want in ["husk_x", "husk_x_2", "husk_x_3"] {
            let dir = new_run_dir(&parent, "husk_x").unwrap();
            assert_eq!(pathutil::base(&dir), want);
        }
    }

    #[test]
    fn formats() {
        assert_eq!(fmt_size(512), "512 B");
        assert_eq!(fmt_size(1536), "1.5 KB");
        assert_eq!(fmt_size(5 << 30), "5.0 GB");
        assert_eq!(fmt_int(1234567), "1,234,567");
        assert_eq!(fmt_int(12), "12");
        assert_eq!(escape(r#"<a href="x">'&'</a>"#), "&lt;a href=&#34;x&#34;&gt;&#39;&amp;&#39;&lt;/a&gt;");
        assert_eq!(file_url(r"C:\Program Files\A b"), "file:///C:/Program%20Files/A%20b");
        assert_eq!(csv_field("a,b"), "\"a,b\"");
        assert_eq!(csv_field(" x"), "\" x\"");
        assert_eq!(csv_field("plain"), "plain");
    }
}
