//! The review limit (`limite-revue`): the stop of a task whose automatic rounds are used up, under the motif that only
//! the board sets (`blocked.motif`, with no `at`: it is no report of its agent's), and the human's retry of it (or, under
//! `approve.coordinator yes`, a coordinator's, finish/coordinator_yes.rs, and once a session's, session_restart.rs).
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
fn motif(t: &Obj) -> Value { json!({ "motif": MOTIF, "msg": rounds::reached(t) }) }
/// Stopped at the limit from here on, or no longer. The motif of a wait its agent reported is left as it is.
pub fn mark(t: &mut Obj, on: bool) {
    if on { let m = motif(t); t.put("blocked", m); } else if t.at("blocked").s("motif") == MOTIF { t.put("blocked", Value::Null); }
}
/// The same for a failure (`fail` lifts an older one): its saved state, the rounds by reason first in its words.
pub fn fail_patch(t: &Obj, failure: &mut Obj, on: bool) -> Obj {
    if !on { return Obj::new(); }
    let m = if failure.b("msg") { failure.t("msg") } else { failure.t("title") };
    let why = rounds::reached(t);
    if !m.starts_with(&why) { failure.put("msg", format!("{why}. {m}")); }
    obj(json!({ "blocked": motif(t) }))
}
/// Words for a task's row, the rounds by reason first when it is stopped at the limit.
pub fn said(t: &Obj, words: &str) -> String { if t.at("blocked").s("motif") == MOTIF { format!("{}. {words}", t.at("blocked").s("msg")) } else { words.to_string() } }
fn has_fallback(t: &Obj) -> bool { !list_of(work(Some(t)).at("worker.fallback")).is_empty() }
/// The agent on it has used its own rounds up and a fallback would take over, but with that turn `review.total` is
/// reached: the fallback would have no round of its own, so the last one counts for `why` and the task stops.
pub fn no_round_for_fallback(t: &Obj) -> bool { has_fallback(t) && rounds::spent(t) + 1 >= rounds::cap(t) }
/// Nothing goes back by itself any more: `review.total` is reached, or the fallback's own rounds too.
pub fn used_up(t: &Obj) -> bool { setting("review.rounds", Some(t)).as_i64() != Some(0) && (rounds::at_cap(t) || has_fallback(t)) }

/// Only the human sends a task that is stopped at the limit back to its agent, or who may in their place.
pub fn refuse_session(t: &Task) -> Res<()> {
    if stopped(t) && !crate::who_speaks::you() && in_your_place(t).is_none() { crate::fail!("{}", super::session_restart::refusal(t)); }
    Ok(())
}
/// Who starts it again in your place, as the task keeps it (`approve.coordinator yes`): a coordinator, or an ordinary
/// session by `tell` or `retry` (`session`). Its counts start again as for you, the restart is kept on the task and told.
pub fn in_your_place(cur: &Obj) -> Option<Value> {
    if !stopped(cur) || crate::who_speaks::you() { return None; }
    if super::coordinator_yes::delegated() { return Some(json!({})); }
    super::session_restart::who(cur)
}
/// The human's retry of a task stopped at the limit: what is open goes to its agent, with every count at 0. None: it is
/// not stopped there.
pub fn retry(t: &Task, note: &str) -> Res<Option<Said>> {
    let _open = super::session_restart::open();
    refuse_session(t)?;
    if !stopped(t) { return Ok(None); }
    let (id, for_you) = (t.s("id"), in_your_place(t).is_some());
    let (rv, owed) = (t.at("review"), t.b("requireApproval"));
    let note = if note.trim().is_empty() { String::new() } else { format!("\n\n{}", note.trim()) };
    let out = if t.s("stage") == "approval" && review_failed(t) && gate::sendable(rv) {
        crate::actions::talk::tell(id, &format!("{}{note}", gate::review_message(rv, true)), false)?
    } else {
        let f = crate::actions::finish_line::failure_of(t).unwrap_or_default();
        if !f.b("agentCanFix") { crate::fail!("{id}: {}", if f.b("next") { f.s("next") } else { "this needs you first." }); }
        crate::actions::talk::tell(id, &format!("{}\n\n{}\n\n{}{note}", f.s("title"), f.s("detail"), f.s("next")), false)?
    };
    update(id, |t| { rounds::reset(t); if for_you { t.put(rounds::KEY, Value::Null); } t.put("requireApproval", owed); Ok(Change::Write) })?;
    let msg = if out.msg.starts_with("queued") { out.msg } else { format!("{id}: sent back to the agent, its rounds start again") };
    Ok(Some(say(get(id).unwrap_or(out.task), msg)))
}
