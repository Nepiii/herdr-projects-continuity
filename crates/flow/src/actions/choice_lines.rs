//! The `Choix:` lines of a commit's message, and the choice each names. A line counts in the paragraphs that end the
//! message, when each of them is made of lines such as `Co-Authored-By: …` only (an agent's program often puts those
//! after a blank line). It names a task by its id (`proj/12#1`) or its short key (`PRJ-12#1`), in any letter case: what
//! counts is the task it names and the number, not how it is written.
use crate::store::keys::{id_of_key, say_id};

/// A line such as `Co-Authored-By: someone`: a word of letters, digits and dashes, a colon, then a value.
fn trailer(l: &str) -> Option<(&str, &str)> {
    let (k, v) = l.split_once(':')?;
    let k = k.trim_end();
    let ok = !k.is_empty() && k.chars().next().is_some_and(|c| c.is_ascii_alphanumeric()) && k.chars().all(|c| c.is_ascii_alphanumeric() || c == '-');
    (ok && !v.trim().is_empty()).then(|| (k, v.trim()))
}
/// The values of the `Choix:` lines that end a commit's message.
pub fn of_message(msg: &str) -> Vec<String> {
    let mut paras: Vec<Vec<&str>> = vec![];
    let mut cur = vec![];
    for l in msg.lines() {
        if l.trim().is_empty() { if !cur.is_empty() { paras.push(std::mem::take(&mut cur)); } } else { cur.push(l.trim()); }
    }
    if !cur.is_empty() { paras.push(cur); }
    let mut out = vec![];
    // The first paragraph is the commit's title: never trailers.
    for p in paras.iter().skip(1).rev() {
        let Some(lines) = p.iter().map(|l| trailer(l)).collect::<Option<Vec<_>>>() else { break };
        let mine: Vec<String> = lines.into_iter().filter(|(k, _)| k.eq_ignore_ascii_case("choix")).map(|(_, v)| v.to_string()).collect();
        out.splice(0..0, mine);
    }
    out
}
/// `repo/12` or `KEY-12` -> the task's id, lowercase; "" when it names none.
fn task_of(r: &str) -> String {
    let r = r.trim();
    if let Some((repo, n)) = r.rsplit_once('/') {
        let (repo, n) = (repo.trim().to_lowercase(), n.trim().to_lowercase());
        if repo.is_empty() || n.is_empty() { return String::new(); }
        // An attempt's id (`proj/1a`) is kept as it is.
        return format!("{repo}/{}", n.parse::<u64>().map(|n| n.to_string()).unwrap_or(n));
    }
    id_of_key(r, None).to_lowercase()
}
/// Whether a line's value names choice `n` of task `of`.
pub fn names(value: &str, of: &str, n: i64) -> bool {
    let Some((task, m)) = value.trim().rsplit_once('#') else { return false };
    m.trim().parse::<i64>().ok() == Some(n) && { let t = task_of(task); !t.is_empty() && t == task_of(of) }
}
/// The line a choice's commit ends with, in both its forms: `Choix: PRJ-12#1 (or Choix: proj/12#1)`, the id alone for a
/// repo with no key.
pub fn line(of: &str, n: i64) -> String {
    let key = say_id(of, &crate::store::keys::repo_keys());
    if key == of { format!("Choix: {of}#{n}") } else { format!("Choix: {key}#{n} (or Choix: {of}#{n})") }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn lines_in_the_paragraphs_that_end_a_message() {
        assert_eq!(of_message("T\n\nChoix: p/1#1\n\nCo-Authored-By: x <y>\nClaude-Session: https://a"), vec!["p/1#1"]);
        assert_eq!(of_message("T\n\nChoix: p/1#1\nCo-Authored-By: x"), vec!["p/1#1"]);
        assert_eq!(of_message("T\n\nchoix : p/1#1\n\nchoix: p/1#2"), vec!["p/1#1", "p/1#2"]);
        assert!(of_message("T\n\nChoix: p/1#1\n\nAnd more words.").is_empty());
        assert!(of_message("Choix: p/1#1").is_empty());
        assert!(of_message("T\n\n* Choix: p/1#1").is_empty());
    }
    #[test]
    fn a_line_names_a_task_in_any_case() {
        assert!(names("conformite/22#1", "conformite/22", 1));
        assert!(names(" Conformite/022 #1", "conformite/22", 1));
        assert!(!names("conformite/22#2", "conformite/22", 1));
        assert!(!names("other/22#1", "conformite/22", 1));
        assert!(!names("#1", "conformite/22", 1));
        assert!(names("Proj/1A#1", "proj/1a", 1) && !names("proj/1#1", "proj/1a", 1));
    }
}
