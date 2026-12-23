//! Which prompt of a saved conversation is a text that was typed in: the whole text as lines of its own (never the same
//! letters inside another message), each prompt standing for one text only.
use super::read_turn::{tail_lines, when, TAIL};
use super::talk::prompts_in;
use crate::json::*;
use std::path::Path;

/// From this many characters on, one line of a text names it by itself.
const TELLS: usize = 40;
/// A prompt that went in: when, and its words with the spaces between them made one.
#[derive(Clone, Debug, PartialEq)]
pub struct Prompt { pub at: i64, pub text: String }

/// The prompts that went in since a moment, oldest first. None: the file cannot be read.
pub fn prompts_since(kind: &str, file: &Path, since: i64) -> Option<Vec<Prompt>> {
    let size = std::fs::metadata(file).ok()?.len();
    let mut bytes = TAIL;
    loop {
        let rows = tail_lines(file, bytes).ok()?;
        let oldest = rows.iter().map(|e| when(e.at("timestamp"))).find(|t| *t != 0);
        if bytes < size && oldest.is_none_or(|t| t >= since) { bytes *= 4; continue; }
        return Some(prompts_in(kind, &rows).into_iter().filter(|(at, _)| *at >= since).map(|(at, t)| Prompt { at, text: norm(&t) }).collect());
    }
}
/// The words alone: no paste tag of the program's, no empty line, one space between two words.
fn norm(s: &str) -> String {
    static TAG: std::sync::LazyLock<regex::Regex> = std::sync::LazyLock::new(|| regex::Regex::new(r"</?pasted_content[^>]*>").unwrap());
    TAG.replace_all(s, "\n").lines().map(|l| l.split_whitespace().collect::<Vec<_>>().join(" ")).filter(|l| !l.is_empty()).collect::<Vec<_>>().join("\n")
}
/// Does this text name itself, wherever it stands? Not a short one: "ok" is said in many places.
pub fn telling(text: &str) -> bool { norm(text).lines().any(|l| l.chars().count() >= TELLS) }

/// The part of a prompt that one text took: the prompt's time, and from where to where.
pub type Part = (i64, usize, usize);
/// The first prompt that holds this text where no other text took it (`gone`). `whole`: all of it, as lines of its own;
/// else its longest line, when that names it (a program may write the rest down in another way).
pub fn find(prompts: &[Prompt], text: &str, since: i64, whole: bool, gone: &[Part]) -> Option<Part> {
    let all = norm(&super::hand_limits::as_typed(text)); // a long one went in as a line naming its file
    let want: String = if whole { all } else { all.lines().max_by_key(|l| l.chars().count())?.chars().take(80).collect() };
    if want.is_empty() || (!whole && want.chars().count() < TELLS) { return None; }
    prompts.iter().filter(|p| p.at >= since).find_map(|p| p.text.match_indices(&want).map(|(i, w)| (p.at, i, i + w.len())).find(|(at, from, to)| {
        let own = (*from == 0 || p.text[..*from].ends_with('\n')) && (*to == p.text.len() || p.text[*to..].starts_with('\n'));
        (own || want.chars().count() >= TELLS) && !gone.iter().any(|g| g.0 == *at && *from < g.2 && g.1 < *to)
    }))
}
