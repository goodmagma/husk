//! Expands, cleans and compares paths the same way on every operating system. Paths are kept as
//! strings: the dictionary, the reports and the window all work with text.

use std::path::{MAIN_SEPARATOR, MAIN_SEPARATOR_STR};
use std::sync::LazyLock;

use regex::Regex;

static WIN_VAR: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"%([^%]+)%").unwrap());
static UNIX_VAR: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"\$(?:\{([^}]*)\}|([A-Za-z0-9_]+))").unwrap());

fn is_sep(c: char) -> bool {
    c == '/' || (cfg!(windows) && c == '\\')
}

/// Replaces `%VAR%` (all systems), `$VAR`, `${VAR}` and `~` (not Windows) and cleans the path.
/// Undefined variables stay as they are.
pub fn expand(p: &str) -> String {
    let mut s = WIN_VAR
        .replace_all(p, |c: &regex::Captures| std::env::var(&c[1]).unwrap_or_else(|_| c[0].to_string()))
        .into_owned();
    if cfg!(windows) {
        s = s.replace('/', "\\");
    } else {
        if (s == "~" || s.starts_with("~/"))
            && let Some(home) = home_dir()
        {
            s = format!("{home}{}", &s[1..]);
        }
        s = UNIX_VAR
            .replace_all(&s, |c: &regex::Captures| {
                let name = c.get(1).or_else(|| c.get(2)).map_or("", |m| m.as_str());
                std::env::var(name).unwrap_or_else(|_| format!("${{{name}}}"))
            })
            .into_owned();
    }
    clean(&s)
}

/// The length of the volume name: `C:` or `\\server\share` on Windows, nothing elsewhere.
fn volume_len(p: &str) -> usize {
    if !cfg!(windows) {
        return 0;
    }
    let b = p.as_bytes();
    if b.len() >= 2 && b[1] == b':' && b[0].is_ascii_alphabetic() {
        return 2;
    }
    // UNC: \\server\share
    if b.len() >= 5 && is_sep(b[0] as char) && is_sep(b[1] as char) && !is_sep(b[2] as char) {
        let rest = &p[2..];
        if let Some(i) = rest.find(is_sep) {
            let after = &rest[i + 1..];
            let j = after.find(is_sep).unwrap_or(after.len());
            if j > 0 {
                return 2 + i + 1 + j;
            }
        }
    }
    0
}

/// The shortest equivalent path, by lexical processing: as Go's `filepath.Clean`.
pub fn clean(p: &str) -> String {
    let vol = volume_len(p);
    let (volume, rest) = p.split_at(vol);
    let volume = volume.replace('/', MAIN_SEPARATOR_STR);
    if rest.is_empty() {
        return if vol > 2 { volume } else { format!("{volume}.") };
    }
    let rooted = rest.starts_with(is_sep);
    let mut out: Vec<&str> = Vec::new();
    for comp in rest.split(is_sep) {
        match comp {
            "" | "." => {}
            ".." => match out.last() {
                Some(&last) if last != ".." => {
                    out.pop();
                }
                _ if rooted => {}
                _ => out.push(".."),
            },
            c => out.push(c),
        }
    }
    let body = out.join(MAIN_SEPARATOR_STR);
    match (rooted, body.is_empty()) {
        (true, _) => format!("{volume}{MAIN_SEPARATOR}{body}"),
        (false, true) => format!("{volume}."),
        (false, false) => format!("{volume}{body}"),
    }
}

/// Whether the file system of this system ignores letter case.
pub fn case_insensitive() -> bool {
    cfg!(any(windows, target_os = "macos"))
}

/// The comparison key of a path.
pub fn key(p: &str) -> String {
    let k = clean(p);
    if case_insensitive() { k.to_lowercase() } else { k }
}

/// The folder of a path, as Go's `filepath.Dir`.
pub fn dir(p: &str) -> String {
    let vol = volume_len(p);
    let rest = &p[vol..];
    let cut = rest.rfind(is_sep).map_or(0, |i| i + 1);
    clean(&format!("{}{}", &p[..vol], &rest[..cut]))
}

/// The last element of a path, as Go's `filepath.Base`.
pub fn base(p: &str) -> String {
    if p.is_empty() {
        return ".".into();
    }
    let trimmed = p.trim_end_matches(is_sep);
    if trimmed.is_empty() {
        return MAIN_SEPARATOR_STR.into();
    }
    let trimmed = &trimmed[volume_len(trimmed)..];
    let name = match trimmed.rfind(is_sep) {
        Some(i) => &trimmed[i + 1..],
        None => trimmed,
    };
    if name.is_empty() { MAIN_SEPARATOR_STR.into() } else { name.into() }
}

/// The extension of the last element, dot included: `.yml` for `.tool.conf.yml`.
pub fn ext(p: &str) -> &str {
    for (i, c) in p.char_indices().rev() {
        if is_sep(c) {
            break;
        }
        if c == '.' {
            return &p[i..];
        }
    }
    ""
}

/// The parent of a key, or `None` for a root.
pub fn parent(key: &str) -> Option<String> {
    let d = dir(key);
    (d != key).then_some(d)
}

/// Whether `key` equals `dir` or is below it (both are keys).
pub fn is_under(key: &str, dir: &str) -> bool {
    if key == dir {
        return true;
    }
    let dir = dir.strip_suffix(MAIN_SEPARATOR).unwrap_or(dir);
    key.len() > dir.len() && key.starts_with(dir) && key[dir.len()..].starts_with(MAIN_SEPARATOR)
}

/// Joins path elements with the separator of the system.
pub fn join(dir: &str, name: &str) -> String {
    if dir.ends_with(is_sep) { format!("{dir}{name}") } else { format!("{dir}{MAIN_SEPARATOR}{name}") }
}

/// Whether a path is absolute.
pub fn is_abs(p: &str) -> bool {
    std::path::Path::new(p).is_absolute()
}

/// The home folder of the user.
pub fn home_dir() -> Option<String> {
    let var = if cfg!(windows) { "USERPROFILE" } else { "HOME" };
    std::env::var(var).ok().filter(|h| !h.is_empty())
}

/// The folder for the user's configuration, as Go's `os.UserConfigDir`: `%APPDATA%` on Windows,
/// `~/Library/Application Support` on macOS, `$XDG_CONFIG_HOME` or `~/.config` elsewhere.
pub fn user_config_dir() -> Option<String> {
    if cfg!(windows) {
        std::env::var("APPDATA").ok().filter(|d| !d.is_empty())
    } else if cfg!(target_os = "macos") {
        home_dir().map(|h| join(&h, "Library/Application Support"))
    } else {
        std::env::var("XDG_CONFIG_HOME")
            .ok()
            .filter(|d| is_abs(d))
            .or_else(|| home_dir().map(|h| join(&h, ".config")))
    }
}

/// Replaces well-known prefixes with the variables used in the dictionaries.
pub fn unexpand(p: &str) -> String {
    let mut pairs: Vec<(String, String)> = Vec::new();
    if cfg!(windows) {
        for v in
            ["LOCALAPPDATA", "APPDATA", "ProgramData", "ProgramFiles(x86)", "ProgramFiles", "USERPROFILE"]
        {
            if let Ok(val) = std::env::var(v)
                && !val.is_empty()
            {
                pairs.push((key(&val), format!("%{v}%")));
            }
        }
    } else if let Some(home) = home_dir() {
        pairs.push((key(&home), "~".into()));
    }
    pairs.sort_by_key(|(prefix, _)| std::cmp::Reverse(prefix.len()));
    let k = key(p);
    let cleaned = clean(p);
    for (prefix, repl) in pairs {
        if is_under(&k, &prefix) {
            return format!("{repl}{}", &cleaned[prefix.len()..]);
        }
    }
    cleaned
}

#[cfg(test)]
mod tests {
    use super::*;

    #[cfg(windows)]
    #[test]
    fn clean_windows() {
        assert_eq!(clean(r"C:\Users\\me\.\x\..\y\"), r"C:\Users\me\y");
        assert_eq!(clean("C:/a/b"), r"C:\a\b");
        assert_eq!(clean(r"C:\"), r"C:\");
        assert_eq!(clean(r"\\srv\share\a\..\b"), r"\\srv\share\b");
        assert_eq!(dir(r"C:\Users"), r"C:\");
        assert_eq!(parent(r"c:\"), None);
        assert_eq!(base(r"C:\Users\me\"), "me");
        assert!(is_under(r"c:\users\me\go\bin", r"c:\users\me\go"));
        assert!(!is_under(r"c:\users\me\gox", r"c:\users\me\go"));
        assert!(is_under(r"c:\x", r"c:\"));
        assert_eq!(key(r"C:\Program Files"), r"c:\program files");
    }

    #[cfg(not(windows))]
    #[test]
    fn clean_unix() {
        assert_eq!(clean("/home//me/./x/../y/"), "/home/me/y");
        assert_eq!(clean("/../a"), "/a");
        assert_eq!(clean("a/../.."), "..");
        assert_eq!(dir("/home"), "/");
        assert_eq!(parent("/"), None);
        assert_eq!(base("/home/me/"), "me");
        assert!(is_under("/home/me/go/bin", "/home/me/go"));
        assert!(is_under("/x", "/"));
    }

    #[test]
    fn expand_variables() {
        // SAFETY: tests that read this variable are in this test only.
        unsafe { std::env::set_var("HUSK_TEST_DIR", "base") };
        let sep = MAIN_SEPARATOR;
        assert_eq!(expand("%HUSK_TEST_DIR%/x"), format!("base{sep}x"));
        assert_eq!(expand("%HUSK_UNDEFINED%/x"), format!("%HUSK_UNDEFINED%{sep}x"));
        #[cfg(not(windows))]
        {
            assert_eq!(expand("$HUSK_TEST_DIR/x"), "base/x");
            assert_eq!(expand("${HUSK_TEST_DIR}/x"), "base/x");
            assert_eq!(expand("$HUSK_UNDEFINED/x"), "${HUSK_UNDEFINED}/x");
        }
    }

    #[test]
    fn extension() {
        assert_eq!(ext(".tool.conf.yml"), ".yml");
        assert_eq!(ext("jcef_1.log"), ".log");
        assert_eq!(ext("README"), "");
    }
}
