//! The launch settings' `deny` rules that close the board's folder to Edit, Write and NotebookEdit but for an agent's own
//! files. Claude Code's deny takes no exception, so the rules name everything but those files: in each folder on the way
//! to one, every name that differs from the next one of the way (by the letter where it first differs), and whole
//! folders beside it. As Claude Code 2.1.330 reads a pattern: a class (`[a-cé]`) and `*` hold, whatever the case of the
//! letters; a class with `!` or `^` first is not a negation there. (A name with a `?` where it differs is not caught.)
use super::place::real;
use std::collections::BTreeSet;
use std::path::{Path, PathBuf};

pub fn deny(roots: &[PathBuf], trusted: &[PathBuf]) -> Vec<String> {
    let mut out = vec![];
    for root in roots {
        let at = real(root);
        let ways: Vec<Vec<String>> = trusted.iter().filter_map(|t| real(t).strip_prefix(&at).map(|w| w.components().map(|c| c.as_os_str().to_string_lossy().into_owned()).collect()).ok()).collect();
        // The folder as it is named, and as the system names it (a Mac's /var is /private/var).
        for base in BTreeSet::from([root.clone(), at]) { folder(&escaped(&base), &ways, &mut out); }
    }
    out
}
fn rule(path: &str) -> String { format!("Edit(/{path})") }
fn escaped(p: &Path) -> String { text(&p.display().to_string()) }
fn text(s: &str) -> String { s.chars().flat_map(|c| ["[]*?\\".contains(c).then_some('\\'), Some(c)]).flatten().collect() }
/// Everything in this folder that is on none of the ways to this agent's files.
fn folder(base: &str, ways: &[Vec<String>], out: &mut Vec<String>) {
    if ways.is_empty() { return out.push(rule(&format!("{base}/**"))); }
    if ways.iter().any(|w| w.is_empty()) { return; } // one of its own: all of it
    let names: BTreeSet<&str> = ways.iter().map(|w| w[0].as_str()).collect();
    let starts: BTreeSet<&str> = names.iter().flat_map(|n| n.char_indices().map(|(k, _)| &n[..k]).chain([*n])).collect();
    for s in starts {
        let at = format!("{base}/{}", text(s));
        if !s.is_empty() && !names.contains(s) { out.push(rule(&at)); }
        let next: Vec<char> = names.iter().filter_map(|n| n.strip_prefix(s)?.chars().next()).collect();
        if next.is_empty() { out.push(rule(&format!("{at}?*"))); continue; }
        out.push(rule(&format!("{at}{}*", others(&next))));
        for c in ["[", "]", "*", "?"] { out.push(rule(&format!("{at}\\{c}*"))); }
    }
    for n in names {
        let rest: Vec<Vec<String>> = ways.iter().filter(|w| w[0] == n).map(|w| w[1..].to_vec()).collect();
        folder(&format!("{base}/{}", text(n)), &rest, out);
    }
}
/// The class of every letter but these (in either case).
fn others(but: &[char]) -> String {
    let free = |c: char| !but.iter().any(|b| b.eq_ignore_ascii_case(&c));
    let mut s = String::from("[");
    for (a, z) in [('0', '9'), ('A', 'Z'), ('a', 'z')] {
        let all: Vec<char> = (a..=z).collect();
        for run in all.split(|c| !free(*c)).filter(|r| !r.is_empty()) {
            s.push(run[0]);
            if run.len() > 1 { s.push('-'); s.push(run[run.len() - 1]); }
        }
    }
    s.extend(" _.,+@%=~#&$':;(){}<>|`\"!^".chars().filter(|c| free(*c)));
    s.push_str("\u{80}-\u{ffff}");
    if free('-') { s.push('-'); }
    s + "]"
}
