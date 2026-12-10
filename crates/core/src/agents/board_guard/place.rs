//! Where a path really is: `.`, `..` and symbolic links followed as the system follows them, for a file that need not
//! be there yet; and the files a pattern (`*`, `?`, `[a-z]`) names.
use std::path::{Component, Path, PathBuf};

/// The real path of an absolute path: what exists of it as the system names it, the rest as it is written.
pub fn real(p: &Path) -> PathBuf { real_at(p, 0) }
fn real_at(p: &Path, links: u32) -> PathBuf {
    let mut cur = PathBuf::from("/");
    for c in p.components() {
        match c {
            Component::ParentDir => { cur.pop(); }
            Component::Normal(n) => {
                cur.push(n);
                if let Ok(r) = cur.canonicalize() { cur = r; continue; }
                // A link to a file that is not there: writing through it makes that file.
                if let (Ok(to), true) = (std::fs::read_link(&cur), links < 20) { cur.pop(); cur = real_at(&cur.join(to), links + 1); }
            }
            _ => {}
        }
    }
    cur
}
/// The paths a pattern names, or the pattern itself when none is there (as the shell takes it). `magic` says which
/// characters of it are a pattern's.
pub fn glob(p: &Path, magic: &dyn Fn(&str) -> bool) -> Vec<PathBuf> {
    let mut found = vec![PathBuf::from("/")];
    for c in p.components() {
        let Component::Normal(n) = c else { if c == Component::ParentDir { for f in &mut found { f.push(".."); } } continue };
        let name = n.to_string_lossy();
        if !magic(&name) { for f in &mut found { f.push(n); } continue; }
        let mut next = vec![];
        for dir in &found {
            let Ok(list) = std::fs::read_dir(dir) else { continue };
            for e in list.flatten() {
                let file = e.file_name().to_string_lossy().into_owned();
                if next.len() < 2000 && file.starts_with('.') == name.starts_with('.') && matches(&name.chars().collect::<Vec<_>>(), &file.chars().collect::<Vec<_>>()) { next.push(dir.join(&file)); }
            }
        }
        if next.is_empty() { return vec![p.to_path_buf()]; }
        found = next;
    }
    found
}
fn matches(pat: &[char], s: &[char]) -> bool {
    match pat.first() {
        None => s.is_empty(),
        Some('*') => (0..=s.len()).any(|k| matches(&pat[1..], &s[k..])),
        Some('?') => !s.is_empty() && matches(&pat[1..], &s[1..]),
        Some('[') => {
            let Some(end) = pat.iter().skip(2).position(|c| *c == ']').map(|k| k + 2) else { return s.first() == Some(&'[') && matches(&pat[1..], &s[1..]) };
            let Some(c) = s.first() else { return false };
            let (not, set) = if matches!(pat[1], '!' | '^') { (true, &pat[2..end]) } else { (false, &pat[1..end]) };
            let mut hit = false;
            let mut k = 0;
            while k < set.len() {
                if k + 2 < set.len() && set[k + 1] == '-' { hit |= set[k] <= *c && *c <= set[k + 2]; k += 3; } else { hit |= set[k] == *c; k += 1; }
            }
            hit != not && matches(&pat[end + 1..], &s[1..])
        }
        Some(p) => s.first() == Some(p) && matches(&pat[1..], &s[1..]),
    }
}
