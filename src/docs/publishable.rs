//! The publishable guard: no file of the repo holds a secret, a personal path, a real machine's address, a confidential
//! term or an unchecked image, so that the repo can be public. Part of `herdr-projects docs --guard` (docs/publishable.md).
pub mod leaks;
pub mod published;
pub mod rules;
pub mod scan;

use rules::{Rules, Term};
use std::path::Path;

/// The file of gitleaks' config, at the repo's root: its own default rules.
pub const GITLEAKS: &str = ".gitleaks.toml";

/// What breaks the publishable guard in the repo this program was built in.
pub fn problems() -> Vec<String> { problems_at(&super::root(), &terms(), &leaks::program(), in_ci()) }
/// The check runs in CI (GitHub sets CI): there, what it cannot check is a failure.
pub fn in_ci() -> bool { std::env::var_os("CI").is_some_and(|v| !v.is_empty()) }

/// What breaks the publishable guard in the repo at `root`: every file it would publish (published.rs), checked with
/// its rules, these terms, and the secrets by the gitleaks program named. Without gitleaks, in CI that is a failure;
/// elsewhere the guard says so and never says the repo is publishable (verdict).
pub fn problems_at(root: &Path, terms: &[Term], gitleaks: &str, ci: bool) -> Vec<String> {
    let rules = match Rules::parse(&std::fs::read_to_string(root.join(rules::FILE)).unwrap_or_default()) { Ok(r) => r, Err(e) => return vec![e] };
    if rules.rules.is_empty() { return vec![format!("{} has no rule: the publishable guard checks nothing (docs/publishable.md)", rules::FILE)]; }
    let files = match published::files_at(root) { Ok(f) => f, Err(e) => return vec![e] };
    let mut out = check(&files, &rules, terms);
    if leaks::installed(gitleaks) {
        match leaks::found(gitleaks, &files, &root.join(GITLEAKS)) { Ok(l) => out.extend(l.iter().map(|l| scan::shown(l, terms))), Err(e) => out.push(e) }
    } else if ci {
        out.push("gitleaks is not installed: in CI the repo is never said publishable without its secrets checked (.github/actions/gitleaks)".into());
    }
    out.dedup();
    out
}

/// The guard's last line when nothing is wrong: the repo is said publishable only when its secrets were checked.
pub fn verdict(secrets_checked: bool) -> String {
    let done = "Guard: every source file is within its size, says what it holds, every made table is up to date";
    if secrets_checked { format!("{done}, and the repo is publishable.") }
    else { format!("{done}. Whether the repo can be published is NOT known: its secrets were not checked, gitleaks is not installed here (docs/publishable.md).") }
}

/// The files given (path, content), checked against the rules and the terms: what any of them breaks.
pub fn check(files: &[(String, Vec<u8>)], rules: &Rules, terms: &[Term]) -> Vec<String> {
    files.iter().flat_map(|(f, b)| scan::file(f, b, rules, terms)).collect()
}

/// Lines as the guard prints them: each path of `paths` that holds a confidential term, a personal path or a name of
/// private work is "fichier refusé n°k" (k from 1, in the order of the paths), raw or already cut, on every line;
/// whatever else a rule or a term finds is cut out (`…`). The output goes into logs.
pub fn shown_lines(lines: Vec<String>, paths: &[String], rules: &Rules, terms: &[Term]) -> Vec<String> {
    let mut refused: Vec<&String> = paths.iter().filter(|p| scan::refused_path(p, rules, terms)).collect();
    refused.sort(); refused.dedup();
    let mut forms: Vec<(String, String)> = vec![];
    for (k, p) in refused.iter().enumerate() {
        let tag = format!("fichier refusé n°{}", k + 1);
        forms.push((p.to_string(), tag.clone()));
        forms.push((scan::said_path(p, rules, terms), tag));
    }
    forms.sort_by_key(|(f, _)| std::cmp::Reverse(f.len()));
    lines.into_iter().map(|l| { let mut l = l; for (f, t) in &forms { l = l.replace(f.as_str(), t); } scan::said_path(&l, rules, terms) }).collect()
}
/// The guard's lines for the repo this program was built in, with `sources` and every file it would publish as the
/// paths (shown_lines).
pub fn shown_in_repo(lines: Vec<String>, sources: &[String]) -> Vec<String> {
    let root = super::root();
    let terms = terms();
    let Ok(rules) = Rules::parse(&std::fs::read_to_string(root.join(rules::FILE)).unwrap_or_default()) else { return cut_terms(lines, &terms) };
    let mut paths: Vec<String> = published::files_at(&root).map(|f| f.into_iter().map(|(p, _)| p).collect()).unwrap_or_default();
    paths.extend(sources.iter().cloned());
    shown_lines(lines, &paths, &rules, &terms)
}
/// Lines of the guard with every confidential term cut out (`…`): a path it names may hold one, and its output goes
/// into logs. Every line `--guard` prints goes through it.
pub fn cut_terms(lines: Vec<String>, terms: &[Term]) -> Vec<String> { lines.into_iter().map(|l| scan::shown(&l, terms)).collect() }
/// The terms of the private list, none when it is not on this machine.
pub fn terms() -> Vec<Term> { rules::terms_at(&rules::terms_path()).unwrap_or_default() }

/// What `--guard` says of what it could not check here: the terms without the private list, the secrets without gitleaks.
pub fn notes() -> Vec<String> {
    let p = rules::terms_path();
    let mut out = vec![match rules::terms_at(&p) {
        Some(t) => format!("Confidential terms: {} checked, from the private list.", t.len()),
        None => format!("Confidential terms: not checked, no private list at {} (docs/publishable.md).", shown(&p)),
    }];
    if !leaks::installed(&leaks::program()) { out.push("Secrets: not checked, gitleaks is not installed here (CI checks them; docs/publishable.md).".into()); }
    out
}
/// The list's path as said: HERDR_PROJECTS_TERMS as given, else from `~/`, never the user's own home folder.
fn shown(p: &Path) -> String { if std::env::var_os("HERDR_PROJECTS_TERMS").is_some_and(|v| !v.is_empty()) { p.display().to_string() } else { rules::TERMS.into() } }
