//! Sending a review back: the reviewer's findings handed to the working agent, by hand, by the gate, or by a
//! coordinator's retry with its note (finish_line.rs passes it on).
use super::finish_line::owed_of;
use super::shared::{say, Said};
use super::talk::tell;
use crate::err::Res;
use crate::gate;
use crate::json::*;
use crate::store::tasks::{assert_unarchived, find, update, Change};

/// Hand the reviewer's findings to the working agent. By hand any time; by itself when the review fails the gate.
pub fn send_review(id: &str) -> Res<Said> { send_review_noted(id, "") }
/// The same, with a note of what to do differently after the findings (a coordinator's `retry <id> <note>`).
pub fn send_review_noted(id: &str, note: &str) -> Res<Said> {
    let cur = find(id)?;
    crate::finish::review_limit::refuse_session(&cur)?;
    if crate::finish::family_stop::is_held(&cur) { return crate::finish::review_limit::retry(&cur, note).map(|s| s.expect("held")); }
    let owed = owed_of(&cur);
    assert_unarchived(&cur)?;
    let rv = cur.at("review");
    if !rv.is_object() || !rv.b("text") { crate::fail!("{} has no review to send.", cur.s("id")); }
    if !gate::sendable(rv) {
        if gate::is_tagged(rv) { crate::fail!("{}: the review found nothing for the agent to fix, so there is nothing to send back.", cur.s("id")); }
        crate::fail!("{} was rated 5 out of 5: there is nothing to send back.", cur.s("id"));
    }
    let note = if note.trim().is_empty() { String::new() } else { format!("\n\n{}", note.trim()) };
    let out = tell(cur.s("id"), &format!("{}{note}", gate::review_message(&crate::store::reviews::as_sent(&cur, rv), true)), false)?;
    let rounds = cur.i("reviewRounds") + 1;
    update(cur.s("id"), |t| { t.put("reviewRounds", rounds); t.put("requireApproval", owed); Ok(Change::Write) })?;
    Ok(say(out.task, format!("{}: review sent to the agent", cur.s("id"))))
}
