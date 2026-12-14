//! The review limit (`limite-revue`): the stop of a task whose automatic rounds are used up, under the motif that only
//! the board sets (`blocked.motif`, with no `at`: it is no report of its agent's), and the human's retry of it (or a
//! coordinator's under `approve.coordinator yes`, finish/coordinator_yes.rs). A family of faults back for the third time
//! stops the task under the same motif, with its own reason (gate/reprises.rs).
use super::{family_stop, rounds};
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
/// Why it stops: `why`, given by the caller (a family of faults that keeps coming back), that of a family's stop still
/// held (finish/family_stop.rs), or the rounds by reason.
fn why(t: &Obj, why: Option<&str>) -> String { why.map(str::to_string).or_else(|| family_stop::why(t)).unwrap_or_else(|| rounds::reached(t)) }
fn motif(t: &Obj, w: Option<&str>) -> Value { json!({ "motif": MOTIF, "msg": why(t, w) }) }
/// A restart, by anyone: while a family's stop is held, taken only with its note (finish/family_stop.rs).
pub fn needs_scope(t: &Obj, note: &str) -> Res<()> { if note.trim().is_empty() { family_stop::held(t)?; } Ok(()) }
/// Stopped at the limit from here on, or no longer. The motif of a wait its agent reported is left as it is.
pub fn mark(t: &mut Obj, on: bool) { mark_why(t, on, None) }
/// The same, with its reason when it is not the rounds by reason.
pub fn mark_why(t: &mut Obj, on: bool, w: Option<&str>) {
    if let (true, Some(w)) = (on, w) { family_stop::set(t, w); }
    if on { let m = motif(t, w); t.put("blocked", m); } else if t.at("blocked").s("motif") == MOTIF { t.put("blocked", Value::Null); }
}
/// The same for a failure (`fail` lifts an older one): its saved state, the rounds by reason first in its words.
pub fn fail_patch(t: &Obj, failure: &mut Obj, on: bool) -> Obj { fail_patch_why(t, failure, on, None) }
/// The same, with its reason when it is not the rounds by reason.
pub fn fail_patch_why(t: &Obj, failure: &mut Obj, on: bool, w: Option<&str>) -> Obj {
    if !on { return Obj::new(); }
    let m = if failure.b("msg") { failure.t("msg") } else { failure.t("title") };
    let why = why(t, w);
    if !m.starts_with(&why) { failure.put("msg", format!("{why}. {m}")); }
    let mut p = obj(json!({ "blocked": motif(t, w) }));
    if let Some(w) = w { family_stop::set(&mut p, w); }
    p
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
    refuse_session(t)?;
    needs_scope(t, note)?;
    if family_stop::is_held(t) { return family_stop::lift(t.s("id"), note, || send_back(t, note)).map(Some); }
    if !stopped(t) { return Ok(None); }
    send_back(t, note).map(Some)
}
/// What is open goes to its agent, with the note after it; every count at 0.
fn send_back(t: &Task, note: &str) -> Res<Said> {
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
    Ok(say(get(id).unwrap_or(out.task), msg))
}
