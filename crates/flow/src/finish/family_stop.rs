//! The stop of a family of faults back a third time (gate/reprises.rs): a field of its own on the task, `familyStop`,
//! that no poll, sync or other stop writes over. The guard is in the two steps every path to the agent ends in: the
//! start of its program (delegate/launch.rs) and a text put in its pane (submit.rs). One function, `lift`, takes it
//! away: the restart with its note, a reduced scope or a question, by one who may approve the task, the first note only.
use crate::err::Res;
use crate::json::*;
use crate::store::tasks::{update, Change};

pub const KEY: &str = "familyStop";
/// Is the task stopped for a family of faults?
pub fn is_held(t: &Obj) -> bool { t.at(KEY).is_object() }
/// The guard: nothing starts or wakes the agent of a task stopped for a family of faults.
pub fn held(t: &Obj) -> Res<()> {
    if is_held(t) { crate::fail!("{} is stopped because {}. Nothing starts its agent but a restart with a reduced scope or a question, given as its note: herdr-projects retry {} \"<the reduced scope, or the question>\".", t.s("id"), t.at(KEY).s("why"), t.s("id")); }
    Ok(())
}
/// The task whose agent's pane this is, when that task is held: nothing is put in that pane.
pub fn pane_held(socket: Option<&str>, pane: &str) -> Option<Obj> {
    if pane.is_empty() { return None; }
    let sock = socket.map(str::to_string).unwrap_or_else(crate::herdr::cli::current_socket);
    crate::store::tasks::list(Default::default()).into_iter().find(|t| is_held(t) && t.at("link").s("pane") == pane && crate::herdr::cli::same_socket(t.at("link").s("socket"), &sock))
}
/// Put on the task in the change that stops it.
pub fn set(t: &mut Obj, why: &str) { t.put(KEY, json!({ "why": why, "at": crate::clock::now() })); }
/// Its reason, when it is held.
pub fn why(t: &Obj) -> Option<String> { is_held(t).then(|| t.at(KEY).t("why")) }
/// The restart with its note takes the stop away, then `send` runs; if it fails, the stop is put back as it was. One
/// write that looks and takes in the task's lock: of two restarts of the same stop, the first wins and the second is
/// refused. Only one who may approve the task lifts it: you, or a coordinator under `approve.coordinator yes`.
pub fn lift<T>(id: &str, note: &str, send: impl FnOnce() -> Res<T>) -> Res<T> {
    if note.trim().is_empty() { crate::fail!("{id}: a restart of a family's stop needs a reduced scope or a question, given as its note."); }
    if !super::coordinator_yes::as_yours() { crate::fail!("{id} is stopped because a family of faults came back a third time: only one who may approve it (the human, or a coordinator under approve.coordinator yes) starts it again."); }
    let mut was = Value::Null;
    update(id, |t| { if !is_held(t) { crate::fail!("{id}: this stop was already lifted by another restart; nothing was sent."); } was = t.at(KEY).clone(); t.del(KEY); Ok(Change::Write) })?;
    let r = send();
    if r.is_err() && !was.is_null() { let _ = update(id, |t| { t.put(KEY, was.clone()); Ok(Change::Write) }); }
    r
}
