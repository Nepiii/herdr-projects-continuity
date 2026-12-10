//! One file checked against the publishable guard's rules and the private terms: its path, and its content (text, or a
//! binary file, refused unless `.publishable` allows it by path: an image shows what no text search reads). What is
//! found is said by file, line and rule, never by the text it found; a term, a personal path or a name of private work
//! in a file's path is cut out of the path.
use super::rules::{Rules, Term};

/// The line a byte of the text is on, from 1.
fn line_of(text: &str, at: usize) -> usize { text[..at].bytes().filter(|b| *b == b'\n').count() + 1 }
/// A letter or a digit: a term next to one is part of a longer word, not the term.
fn word_char(c: Option<char>) -> bool { c.is_some_and(|c| c.is_alphanumeric()) }

/// Where a term is in a text, as a whole word: its start and its end.
fn term_places<'a>(term: &'a Term, text: &'a str) -> impl Iterator<Item = (usize, usize)> + 'a {
    term.re.find_iter(text).filter(|m| !word_char(text[..m.start()].chars().next_back()) && !word_char(text[m.end()..].chars().next())).map(|m| (m.start(), m.end()))
}

/// A file's path as the guard says it: every confidential term in it replaced by `…`.
pub fn shown(path: &str, terms: &[Term]) -> String {
    let mut cut: Vec<(usize, usize)> = terms.iter().flat_map(|t| term_places(t, path).collect::<Vec<_>>()).collect();
    cut.sort();
    let (mut out, mut at) = (String::new(), 0);
    for (s, e) in cut { if s >= at { out.push_str(&path[at..s]); out.push('…'); at = e; } else if e > at { at = e; } }
    out + &path[at..]
}

/// A path with what a rule finds in it (and no example allows) replaced by `…`: the guard's output goes into logs.
fn cut_rules(path: &str, rules: &Rules) -> String {
    let mut cut: Vec<(usize, usize)> = rules.rules.iter().flat_map(|r| r.re.find_iter(path).filter(|m| !rules.allowed(m.as_str())).map(|m| (m.start(), m.end())).collect::<Vec<_>>()).collect();
    cut.sort();
    let (mut out, mut at) = (String::new(), 0);
    for (s, e) in cut { if s >= at { out.push_str(&path[at..s]); out.push('…'); at = e; } else if e > at { at = e; } }
    out + &path[at..]
}

/// Whether a file's path holds a confidential term, or what a rule finds and no example allows.
pub fn refused_path(path: &str, rules: &Rules, terms: &[Term]) -> bool {
    terms.iter().any(|t| term_places(t, path).next().is_some()) || rules.rules.iter().any(|r| r.re.find_iter(path).any(|m| !rules.allowed(m.as_str())))
}
/// A text with every term and every rule's find cut out (`…`).
pub fn said_path(path: &str, rules: &Rules, terms: &[Term]) -> String { cut_rules(&shown(path, terms), rules) }

/// What breaks a rule in one file: `file` its path in the repo, `bytes` its content.
pub fn file(file: &str, bytes: &[u8], rules: &Rules, terms: &[Term]) -> Vec<String> {
    let mut out = vec![];
    let name = said_path(file, rules, terms);
    // Its path first: a folder or a file named after a client or a machine is published as well.
    for r in &rules.rules {
        if r.re.find_iter(file).any(|m| !rules.allowed(m.as_str())) { out.push(format!("{name}: its path holds {} ({})", r.what, r.name)); }
    }
    if terms.iter().any(|t| term_places(t, file).next().is_some()) { out.push(format!("{name}: its path holds a confidential term")); }
    match std::str::from_utf8(bytes) {
        Ok(text) => {
            for r in &rules.rules {
                for m in r.re.find_iter(text).filter(|m| !rules.allowed(m.as_str())) {
                    out.push(format!("{name}:{}: {} ({})", line_of(text, m.start()), r.what, r.name));
                }
            }
            let mut lines: Vec<usize> = terms.iter().flat_map(|t| term_places(t, text).map(|(s, _)| line_of(text, s)).collect::<Vec<_>>()).collect();
            lines.sort(); lines.dedup();
            for l in lines { out.push(format!("{name}:{l}: a confidential term")); }
        }
        // A binary file: an image or a video shows what was on a screen, which no search of its bytes reads.
        Err(_) if !rules.binary.iter().any(|b| b == file) => out.push(format!("{name}: a binary file (an image, a video, a capture): not published unless {} allows it by path (`binary <path>`), once a person has looked at it", super::rules::FILE)),
        Err(_) => {}
    }
    out
}
