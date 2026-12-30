//! The description of a pull request the board opens: the agent's closing note, line for line, else its report's message
//! with its own lines, else what it said last; then the `Task:` line and the `Closes #N` lines. The task keeps the words
//! in `prText` when its agent reports its work finished. They are written once, when the pull request is opened: from
//! then on its description is whoever's edits it (only land/closes.rs still adds or takes off its own lines).
use super::work_note::{of_work, spend, CHAT, PLAN};
use crate::json::*;
use crate::land::closes::with_lines;
use crate::store::tasks::Task;

/// The longest description, in bytes: GitHub takes 65,536 characters, and none is shorter than a byte.
pub const MAX: usize = 65536;
const CUT: &str = "[cut here: the closing note is longer than a pull request's description may be]";

/// Kept when the work is finished (its agent's report, or your "finish"): the closing note of this work, whichever of its
/// turns wrote it (work_note.rs). With none, the note kept from an earlier round of the same work stands; with none of
/// those either, this report's own message. A plan's note, and a chat's with no change to land, describe no work.
pub fn keep(t: &mut Task, report: &str) {
    if crate::plan::pending(t) { return spend(t, PLAN); }
    if crate::chat_only::is_chat(t) { return spend(t, CHAT); }
    let note = of_work(t).map(|n| clean(&n));
    if let Some(n) = note { t.put("prText", json!({ "text": fit(&n, MAX), "note": true })); return; }
    if t.at("prText").b("note") {
        // The note there is the one kept already: it is the description, whatever came since.
        if crate::flow::task::note_stat(t).is_some_and(|n| fit(&clean(&n.1), MAX) == t.at("prText").s("text")) { t.del("noteNotUsed"); }
        return;
    }
    let said = clean(report);
    t.put("prText", if said.is_empty() { Value::Null } else { json!({ "text": fit(&said, MAX), "note": false }) });
}
/// The description, and the issues it has a `Closes #N` line of the board's for. `said`: what the agent said last.
pub fn body(t: &Task, said: &str, task_ref: &str, issues: &[u64]) -> (String, Vec<u64>) {
    let words = [t.at("prText").t("text"), clean(said), t.t("title")].into_iter().find(|s| !s.is_empty()).unwrap_or_default();
    let tail = format!("\n\nTask: {task_ref}");
    let closes: usize = 2 + issues.iter().map(|n| format!("Closes #{n}\n").len()).sum::<usize>();
    with_lines(&format!("{}{tail}", fit(&words, MAX.saturating_sub(tail.len() + closes))), issues)
}
/// Its lines as they are, ended the one way, with no control character (gh could not be given one).
fn clean(text: &str) -> String {
    let t = text.replace("\r\n", "\n").replace('\r', "\n");
    t.chars().filter(|c| matches!(c, '\n' | '\t') || !c.is_control()).collect::<String>().trim().to_string()
}
/// A line a repo's CI looks for in the description, alone on its line: when it was asked for, what it corrects.
pub(super) fn looked_for(line: &str) -> bool { crate::re!(r"(?i)^\s*(?:[-*] )?(?:demande|corrige)\s*:").is_match(line) }
/// The text in at most `room` bytes: cut after a whole line where it can be, with the lines a CI looks for kept from
/// what is left out, each still alone on its line.
fn fit(text: &str, room: usize) -> String {
    if text.len() <= room { return text.to_string(); }
    const FENCE: &str = "```";
    let mut left = room.saturating_sub(CUT.len() + FENCE.len() + 5); // the two, and the line ends around them
    let lines: Vec<&str> = text.lines().collect();
    let mut kept = vec![false; lines.len()];
    for (i, l) in lines.iter().enumerate() { if looked_for(l) && l.len() < left { kept[i] = true; left -= l.len() + 1; } }
    let (mut out, mut at, mut code) = (String::new(), 0, false);
    while at < lines.len() {
        let l = lines[at];
        if !kept[at] {
            if l.len() >= left {
                // One line longer than all the room there is: its start, rather than nothing.
                if out.trim().is_empty() { let mut end = left.min(l.len()); while !l.is_char_boundary(end) { end -= 1; } out.push_str(&l[..end]); out.push('\n'); at += 1; }
                break;
            }
            left -= l.len() + 1;
        }
        if l.trim_start().starts_with(FENCE) { code = !code; }
        out.push_str(l); out.push('\n'); at += 1;
    }
    let mut out = out.trim_end().to_string();
    if code { out.push('\n'); out.push_str(FENCE); } // what follows is no part of a block of code cut in two
    out.push_str("\n\n"); out.push_str(CUT);
    let rest: Vec<&str> = (at..lines.len()).filter(|i| kept[*i]).map(|i| lines[i]).collect();
    if !rest.is_empty() { out.push_str("\n\n"); out.push_str(&rest.join("\n")); }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn cut() {
        assert_eq!(fit("a\nb", 3), "a\nb");
        let long = format!("Un\n```\n{}Demande : 2026-12-27 09:15, mail\n```\n- Corrige : #3, cause D", "é\n".repeat(300));
        for room in 160..400 {
            let c = fit(&long, room);
            assert!(c.len() <= room && c.starts_with("Un\n```\né\n"), "{room}: {c}");
            assert!(c.ends_with(&format!("\n```\n\n{CUT}\n\nDemande : 2026-12-27 09:15, mail\n- Corrige : #3, cause D")), "{room}: {c}");
        }
        // one line longer than the room, cut between two characters
        let c = fit(&"é".repeat(300), 201);
        assert!(c.len() <= 201 && c.starts_with("éé") && c.ends_with(CUT), "{c}");
        assert!(!fit(&"La demande : rien\n".repeat(99), 300).contains("\n\nLa demande"), "only a line that starts with it");
    }
    #[test]
    fn words() {
        let t = obj(json!({ "title": "T", "prText": { "text": "Note." } }));
        assert_eq!(body(&t, "Said.", "X-1", &[3]), ("Note.\n\nTask: X-1\n\nCloses #3".into(), vec![3]));
        assert_eq!(body(&obj(json!({ "title": "T" })), "Said.\r\nMore.\u{0}", "X-1", &[]).0, "Said.\nMore.\n\nTask: X-1");
        assert_eq!(body(&obj(json!({ "title": "T" })), " ", "X-1", &[]).0, "T\n\nTask: X-1");
    }
}
