//! A project coordinator is given its repo's brief (docs/PROJECT.md, brief.rs) when its program starts and in every
//! autopilot wake: one line in square brackets with the first message typed in then, read from the repo at that
//! moment, so that it chooses the next task with the project's goal, deadline, deliverables and next step in mind. It
//! is never part of its standing rules: a brief changes often, and what it says is information, not instructions. The
//! chat shows your message, or the wake, without it.
use super::co::{Co, Level};
use super::state::home;

/// The board's line to put with the message (`head`), with the brief after it: a project coordinator's whose repo has
/// one. Any other coordinator, or a repo with no brief: `head` as it was.
pub fn with_brief(co: &Co, head: Option<String>) -> Option<String> {
    let Level::Project(_) = &co.level else { return head };
    let b = crate::brief::read(&home(co));
    let Some(line) = crate::brief::words::for_coordinator(b.as_ref(), crate::brief::days::today()) else { return head };
    Some(match head { Some(h) => format!("{h}\n\n{line}"), None => line })
}
/// Words typed in, without the brief's line the board put with them: what the chat shows of your message, or a wake.
pub fn without_brief(text: &str) -> String {
    if !text.contains(crate::brief::words::HEAD) { return text.to_string(); }
    text.split("\n\n").filter(|p| !p.starts_with(crate::brief::words::HEAD)).collect::<Vec<_>>().join("\n\n").trim().to_string()
}
