//! The scan as plain text, printed by the command line.

use std::io::{self, Write};

use super::{Files, file_count, fmt_date, fmt_size};
use crate::model::{Finding, ItemType, Status};
use crate::scanner::Report;

/// What [`write_text`] prints.
#[derive(Clone, Debug)]
pub struct TextOptions {
    /// The statuses listed folder by folder; the others are one summary line each.
    pub statuses: Vec<Status>,
    /// The match and the notes under each folder.
    pub verbose: bool,
}

impl Default for TextOptions {
    fn default() -> Self {
        TextOptions { statuses: Status::DEFAULT_LISTED.to_vec(), verbose: false }
    }
}

/// Reads a comma-separated list of statuses; `all` selects every status.
pub fn parse_statuses(list: &str) -> Result<Vec<Status>, String> {
    if list.trim() == "all" {
        return Ok(Status::ALL.to_vec());
    }
    let mut out = Vec::new();
    for item in list.split(',') {
        let s = item.trim().to_lowercase();
        if s.is_empty() {
            continue;
        }
        match Status::parse(&s) {
            Some(st) => out.push(st),
            None => {
                let valid: Vec<&str> = Status::ALL.iter().map(|s| s.as_str()).collect();
                return Err(format!("unknown status \"{s}\" (valid: {}, all)", valid.join(", ")));
            }
        }
    }
    Ok(out)
}

/// Prints the scan: sources, dictionary, findings by status, PATH entries.
pub fn write_text(w: &mut dyn Write, rep: &Report, opt: &TextOptions) -> io::Result<()> {
    writeln!(w, "Installed programs:")?;
    for s in &rep.sources {
        writeln!(w, "  {:<12} {:>5} items", s.label, s.count)?;
    }
    writeln!(
        w,
        "Dictionary: {} entries; {}/{} programs detected, {} known folders found",
        rep.dictionary.len(),
        rep.installed,
        rep.apps,
        rep.known_paths
    )?;
    for l in &rep.dictionary.loaded {
        writeln!(w, "  {l}")?;
    }
    for e in &rep.dictionary.errors {
        writeln!(w, "  ! {e}")?;
    }

    for s in Status::ALL {
        let items: Vec<&Finding> = rep.results.iter().filter(|r| r.status == s).collect();
        let listed = opt.statuses.contains(&s);
        if items.is_empty() || (!listed && s == Status::Ignored) {
            continue;
        }
        let size: u64 = items.iter().map(|r| r.size).sum();
        writeln!(w, "\n{}: {}, {}", s.title(), count_items(&items), fmt_size(size))?;
        if !listed {
            continue;
        }
        writeln!(w, "  {:>10}  {:<10}  {:<10}  PATH", "SIZE", "MODIFIED", "SOURCE")?;
        for r in items {
            let mut p = r.path.clone();
            if r.item_type == ItemType::Files && r.files > 1 {
                p += &format!(" ({})", file_count(r.files));
            }
            writeln!(
                w,
                "  {:>10}  {:<10}  {:<10}  {p}",
                fmt_size(r.size),
                fmt_date(r.last_write),
                r.source.as_str()
            )?;
            if opt.verbose {
                for line in [&r.matched, &r.details] {
                    if !line.is_empty() {
                        writeln!(w, "{:38}{line}", "")?;
                    }
                }
            }
        }
    }

    writeln!(w, "\nEnvironment variables to review: {}", rep.env_issues.len())?;
    for i in &rep.env_issues {
        writeln!(w, "  [{} {}] {}: {}", i.variable, i.scope, i.problem, i.entry)?;
        if opt.verbose && !i.details.is_empty() {
            writeln!(w, "      {}", i.details)?;
        }
    }
    let all: Vec<&Finding> = rep.results.iter().collect();
    writeln!(w, "\nScanned {} in {:.1}s", count_items(&all), rep.duration_ms as f64 / 1000.0)
}

/// A list of findings in words: `12 folders`, `3 file groups`, `5 folders, 1 file group`.
fn count_items(items: &[&Finding]) -> String {
    let groups = items.iter().filter(|r| r.item_type == ItemType::Files).count();
    let folders = items.len() - groups;
    let plural =
        |n: usize, one: &str, many: &str| if n == 1 { format!("1 {one}") } else { format!("{n} {many}") };
    let mut parts = Vec::new();
    if folders > 0 || groups == 0 {
        parts.push(plural(folders, "folder", "folders"));
    }
    if groups > 0 {
        parts.push(plural(groups, "file group", "file groups"));
    }
    parts.join(", ")
}

/// Prints the paths of the report files.
pub fn write_file_list(w: &mut dyn Write, f: &Files) -> io::Result<()> {
    writeln!(w, "\nFolder:      {}", f.dir)?;
    writeln!(w, "Report:      {}", f.html)?;
    writeln!(w, "CSV:         {}", f.csv)?;
    writeln!(w, "Programs:    {}", f.programs)?;
    writeln!(w, "Environment: {}", f.env)?;
    if f.suggest_n > 0 {
        writeln!(w, "Suggestions: {} ({} entries)", f.suggestions, f.suggest_n)?;
    }
    Ok(())
}
