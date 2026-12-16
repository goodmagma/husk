//! Wildcards in the dictionary: `*`, `?` and `[...]`, in program names and in paths.

/// Whether `name` matches `pattern` as a whole. `*` and `?` do not match a path separator. A
/// malformed pattern (an unclosed `[`) matches nothing.
pub fn matches(pattern: &str, name: &str) -> bool {
    let p: Vec<char> = pattern.chars().collect();
    let n: Vec<char> = name.chars().collect();
    match_from(&p, &n).unwrap_or(false)
}

/// Whether `pattern` is well formed.
pub fn valid(pattern: &str) -> bool {
    let p: Vec<char> = pattern.chars().collect();
    match_from(&p, &[]).is_some()
}

fn is_sep(c: char) -> bool {
    c == '/' || (cfg!(windows) && c == '\\')
}

/// `None` for a malformed pattern.
fn match_from(p: &[char], n: &[char]) -> Option<bool> {
    // Iterative matching with backtracking to the last star.
    let (mut pi, mut ni) = (0, 0);
    let mut star: Option<(usize, usize)> = None;
    let mut result = None;
    loop {
        if pi < p.len() {
            match p[pi] {
                '*' => {
                    star = Some((pi, ni));
                    pi += 1;
                    continue;
                }
                '?' if ni < n.len() && !is_sep(n[ni]) => {
                    pi += 1;
                    ni += 1;
                    continue;
                }
                '[' => {
                    let (ok, len) = class(&p[pi..], n.get(ni).copied())?;
                    if ok {
                        pi += len;
                        ni += 1;
                        continue;
                    }
                }
                c if c != '?' && ni < n.len() && c == n[ni] => {
                    pi += 1;
                    ni += 1;
                    continue;
                }
                _ => {}
            }
        } else if ni == n.len() {
            result.get_or_insert(true);
            break;
        }
        // Mismatch: let the last star take one more character, if it may.
        match star {
            Some((sp, sn)) if sn < n.len() && !is_sep(n[sn]) => {
                star = Some((sp, sn + 1));
                pi = sp + 1;
                ni = sn + 1;
            }
            _ => {
                result.get_or_insert(false);
                break;
            }
        }
    }
    // The rest of the pattern must be well formed even when the match ended early.
    check_rest(p)?;
    result
}

/// Checks that every `[` of the pattern is closed.
fn check_rest(p: &[char]) -> Option<()> {
    let mut i = 0;
    while i < p.len() {
        if p[i] == '[' {
            let (_, len) = class(&p[i..], None)?;
            i += len;
        } else {
            i += 1;
        }
    }
    Some(())
}

/// Matches a character class at the start of `p` (`[abc]`, `[a-z]`, `[!x]`, `[^x]`). Returns
/// whether `c` is in it and the length of the class; `None` when the class is not closed.
fn class(p: &[char], c: Option<char>) -> Option<(bool, usize)> {
    let mut i = 1;
    let negated = matches!(p.get(i), Some('!' | '^'));
    if negated {
        i += 1;
    }
    let mut found = false;
    let mut first = true;
    loop {
        let lo = *p.get(i)?;
        if lo == ']' && !first {
            i += 1;
            break;
        }
        first = false;
        let mut hi = lo;
        if p.get(i + 1) == Some(&'-') && p.get(i + 2).is_some_and(|&h| h != ']') {
            hi = p[i + 2];
            i += 3;
        } else {
            i += 1;
        }
        if let Some(c) = c
            && lo <= c
            && c <= hi
        {
            found = true;
        }
    }
    let ok = c.is_some_and(|c| !is_sep(c)) && found != negated;
    Some((ok, i))
}

/// The existing paths matching a pattern, sorted. Letter case is ignored where the file system
/// ignores it. Without wildcards, the path itself when it exists.
pub fn glob(pattern: &str) -> Vec<String> {
    let opts = glob::MatchOptions {
        case_sensitive: !crate::pathutil::case_insensitive(),
        require_literal_separator: true,
        require_literal_leading_dot: false,
    };
    let Ok(paths) = glob::glob_with(pattern, opts) else { return Vec::new() };
    let mut out: Vec<String> =
        paths.filter_map(Result::ok).map(|p| p.to_string_lossy().into_owned()).collect();
    out.sort();
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn patterns() {
        assert!(matches("foo*", "foo editor 2.1"));
        assert!(matches("*editor*", "foo editor"));
        assert!(matches("f?o", "foo"));
        assert!(!matches("f?o", "fo"));
        assert!(matches("jcef_[0-9]*.log", "jcef_12.log"));
        assert!(matches("[!a]x", "bx"));
        assert!(!matches("[!a]x", "ax"));
        assert!(!matches("foo", "foobar"));
        assert!(matches("*", ""));
        assert!(!matches("a*", "a/b"));
        assert!(!matches("[abc", "a"));
        assert!(!valid("x[abc"));
        assert!(valid("x[a-c]*"));
    }
}
