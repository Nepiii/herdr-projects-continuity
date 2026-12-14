//! The review limit (`limite-revue`): the stop of a task whose automatic rounds are used up, under the motif that only
//! the board sets (`blocked.motif`, with no `at`: it is no report of its agent's), and the human's retry of it (or a
//! coordinator's under `approve.coordinator yes`, finish/coordinator_yes.rs). A family of faults back for the third time
//! stops the task the same way, with the family and its forms as its reason (gate/reprises.rs).
use super::rounds;
use crate::actions::shared::{say, Said};
use crate::err::Res;
use crate::gate;
use crate::json::*;
use crate::store::settings::lookup::{setting, work};
use crate::store::settings::values::list_of;
use crate::status_words::review_failed;
use crate::store::tasks::{get, update, Change, Task};

pub const MOTIF: &str = "limite-revue";
/// Is the task stopped at the review limit?
pub fn stopped(t: &Obj) -> bool { t.at("blocked").s("motif") == MOTIF && ["approval", "failed", "asks"].contains(&t.s("stage")) }
/// Its reason: `why` when the caller gives one (a family of faults that keeps coming back), else a family's reason it
/// already has (a poll or a failed check that stops it again never replaces it), else the rounds by reason.
fn motif(t: &Obj, why: Option<&str>) -> Value {
    let kept = family(t).then(|| t.at("blocked").t("msg"));
    json!({ "motif": MOTIF, "msg": why.map(str::to_string).or(kept).unwrap_or_else(|| rounds::reached(t)) })
}
/// Is it stopped there because a family of faults keeps coming back (gate/reprises.rs)?
fn family(t: &Obj) -> bool { t.at("blocked").s("motif") == MOTIF && t.at("blocked").s("msg").starts_with(gate::FAMILY_STOP) }
/// Stopped at the limit from here on, or no longer. The motif of a wait its agent reported is left as it is.
pub fn mark(t: &mut Obj, on: bool) { mark_why(t, on, None) }
/// The same, with its reason when it is not the rounds by reason.
pub fn mark_why(t: &mut Obj, on: bool, why: Option<&str>) {
    if on { let m = motif(t, why); t.put("blocked", m); } else if t.at("blocked").s("motif") == MOTIF { t.put("blocked", Value::Null); }
}
/// The same for a failure (`fail` lifts an older one): its saved state, the rounds by reason first in its words.
pub fn fail_patch(t: &Obj, failure: &mut Obj, on: bool) -> Obj { fail_patch_why(t, failure, on, None) }
/// The same, with its reason when it is not the rounds by reason.
pub fn fail_patch_why(t: &Obj, failure: &mut Obj, on: bool, why: Option<&str>) -> Obj {
    if !on { return Obj::new(); }
    let m = if failure.b("msg") { failure.t("msg") } else { failure.t("title") };
    let blocked = motif(t, why);
    let why = blocked.t("msg");
    if !m.starts_with(&why) { failure.put("msg", format!("{why}. {m}")); }
    obj(json!({ "blocked": blocked }))
}
/// Words for a task's row, the rounds by reason first when it is stopped at the limit.
pub fn said(t: &Obj, words: &str) -> String { if t.at("blocked").s("motif") == MOTIF { format!("{}. {words}", t.at("blocked").s("msg")) } else { words.to_string() } }
fn has_fallback(t: &Obj) -> bool { !list_of(work(Some(t)).at("worker.fallback")).is_empty() }
/// The agent on it has used its own rounds up and a fallback would take over, but with that turn `review.total` is
/// reached: the fallback would have no round of its own, so the last one counts for `why` and the task stops.
pub fn no_round_for_fallback(t: &Obj) -> bool { has_fallback(t) && rounds::spent(t) + 1 >= rounds::cap(t) }
/// Nothing goes back by itself any more: `review.total` is reached, or the fallback's own rounds too.
pub fn used_up(t: &Obj) -> bool { setting("review.rounds", Some(t)).as_i64() != Some(0) && (rounds::at_cap(t) || has_fallback(t)) }

/// Only the human sends a task that is stopped at the limit back to its agent, or a coordinator under
/// `approve.coordinator yes`.
/// What lifts the stop, with the note it gives (`retry`, a review or a failure sent, words told; empty when it gives
/// none): a session refused as below, and a family's stop only with a reduced scope or a question as its note.
pub fn lift(t: &Task, note: &str) -> Res<()> {
    refuse_session(t)?;
    if stopped(t) && family(t) && note.trim().is_empty() { crate::fail!("{}: stopped because a family of faults keeps coming back; restart it with a reduced scope or a question as its note: herdr-projects retry {} \"<the scope, or the question>\".", t.s("id"), t.s("id")); }
    Ok(())
}
pub fn refuse_session(t: &Task) -> Res<()> {
    if stopped(t) && !super::coordinator_yes::as_yours() { crate::fail!("{} is stopped at the review limit ({MOTIF}): only the human starts it again.", t.s("id")); }
    Ok(())
}
/// A coordinator starts it again in your place (`approve.coordinator yes`): its counts start again as for you, the
/// restart is kept on the task and told.
pub fn by_coordinator(cur: &Obj) -> bool { stopped(cur) && !crate::who_speaks::you() && super::coordinator_yes::delegated() }
/// The human's retry of a task stopped at the limit: what is open goes to its agent, with every count at 0. None: it is
/// not stopped there.
pub fn retry(t: &Task, note: &str) -> Res<Option<Said>> {
    lift(t, note)?;
    if !stopped(t) { return Ok(None); }
    let (id, co) = (t.s("id"), by_coordinator(t));
    let (rv, owed) = (t.at("review"), t.b("requireApproval"));
    let note = if note.trim().is_empty() { String::new() } else { format!("\n\n{}", note.trim()) };
    let out = if t.s("stage") == "approval" && review_failed(t) && gate::sendable(rv) {
        crate::actions::talk::tell(id, &format!("{}{note}", gate::review_message(&crate::store::reviews::as_sent(t, rv), true)), false)?
    } else {
        let f = crate::actions::finish_line::failure_of(t).unwrap_or_default();
        if !f.b("agentCanFix") { crate::fail!("{id}: {}", if f.b("next") { f.s("next") } else { "this needs you first." }); }
        crate::actions::talk::tell(id, &format!("{}\n\n{}\n\n{}{note}", f.s("title"), f.s("detail"), f.s("next")), false)?
    };
    update(id, |t| { rounds::reset(t); if co { t.put(rounds::KEY, Value::Null); } t.put("requireApproval", owed); Ok(Change::Write) })?;
    let msg = if out.msg.starts_with("queued") { out.msg } else { format!("{id}: sent back to the agent, its rounds start again") };
    Ok(Some(say(get(id).unwrap_or(out.task), msg)))
}
