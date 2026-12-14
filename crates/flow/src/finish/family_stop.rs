//! The stop of a family of faults back a third time (gate/reprises.rs): a field of its own on the task, `familyStop`,
//! that no poll, sync or other stop writes over. One guard, `held`, is called by everything that starts or wakes the
//! agent; one function, `lift`, takes it away: the restart with its note, a reduced scope or a question.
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
/// Put on the task in the change that stops it.
pub fn set(t: &mut Obj, why: &str) { t.put(KEY, json!({ "why": why, "at": crate::clock::now() })); }
/// Its reason, when it is held.
pub fn why(t: &Obj) -> Option<String> { is_held(t).then(|| t.at(KEY).t("why")) }
/// The restart with its note takes the stop away, then `send` runs; if it fails, the stop is put back as it was.
pub fn lift<T>(id: &str, note: &str, send: impl FnOnce() -> Res<T>) -> Res<T> {
    if note.trim().is_empty() { crate::fail!("{id}: a restart of a family's stop needs a reduced scope or a question, given as its note."); }
    let mut was = Value::Null;
    update(id, |t| { was = t.at(KEY).clone(); t.del(KEY); Ok(Change::Write) })?;
    let r = send();
    if r.is_err() && !was.is_null() { let _ = update(id, |t| { t.put(KEY, was.clone()); Ok(Change::Write) }); }
    r
}
