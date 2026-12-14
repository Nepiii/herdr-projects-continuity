//! The stop of a family of faults back a third time (gate/reprises.rs): a field of its own on the task, `familyStop`,
//! that no poll, sync or other stop writes over. The guard is in the two steps every path to the agent ends in: the
//! start of its program (delegate/launch.rs) and a text put in its pane (submit.rs). One function, `lift`, takes it
//! away: the restart with its note, a reduced scope or a question, by one who may approve the task, the first note only.
//! The stop stays on until the note has reached the agent: only the restart's own steps (this thread, or the restart job
//! it hands the note to) go through meanwhile, under its `lifting` mark; a delivery that fails leaves the stop on and
//! the task as it was, so the same restart can be made again.
use crate::err::Res;
use crate::json::*;
use crate::store::tasks::{update, Change};

pub const KEY: &str = "familyStop";
/// Is the task stopped for a family of faults?
pub fn is_held(t: &Obj) -> bool { t.at(KEY).is_object() }
thread_local! { static LIFTING: std::cell::RefCell<Option<(String, String)>> = const { std::cell::RefCell::new(None) }; }
/// This thread runs the restart of this task's stop: its own steps go through.
fn mine(t: &Obj) -> bool { let m = t.at(KEY).t("lifting"); !m.is_empty() && LIFTING.with(|l| l.borrow().as_ref().is_some_and(|(id, k)| id == t.s("id") && *k == m)) }
/// The restart's mark, to hand on to the restart job that delivers its note (`--lift <mark>`), when this thread runs it.
pub fn handed(id: &str) -> Option<String> { LIFTING.with(|l| l.borrow().as_ref().filter(|(i, _)| i == id).map(|(_, k)| k.clone())) }
/// `f` as another process would run it: without this thread's restart of a stop.
pub fn elsewhere<T>(f: impl FnOnce() -> T) -> T { let was = LIFTING.with(|l| l.borrow_mut().take()); let r = f(); LIFTING.with(|l| *l.borrow_mut() = was); r }
/// The guard: nothing starts or wakes the agent of a task stopped for a family of faults, but its restart's own steps.
pub fn held(t: &Obj) -> Res<()> {
    if is_held(t) && !mine(t) { crate::fail!("{} is stopped because {}. Nothing starts its agent but a restart with a reduced scope or a question, given as its note: herdr-projects retry {} \"<the reduced scope, or the question>\".", t.s("id"), t.at(KEY).s("why"), t.s("id")); }
    Ok(())
}
/// The task whose agent's pane this is, when that task is held: nothing is put in that pane.
pub fn pane_held(socket: Option<&str>, pane: &str) -> Option<Obj> {
    if pane.is_empty() { return None; }
    let sock = socket.map(str::to_string).unwrap_or_else(crate::herdr::cli::current_socket);
    crate::store::tasks::list(Default::default()).into_iter().find(|t| held(t).is_err() && t.at("link").s("pane") == pane && crate::herdr::cli::same_socket(t.at("link").s("socket"), &sock))
}
/// Put on the task in the change that stops it.
pub fn set(t: &mut Obj, why: &str) { t.put(KEY, json!({ "why": why, "at": crate::clock::now() })); }
/// Its reason, when it is held.
pub fn why(t: &Obj) -> Option<String> { is_held(t).then(|| t.at(KEY).t("why")) }
/// What the restart changes on the task, put back as it was when its note does not reach the agent.
const KEPT: [&str; 16] = ["stage", "msg", "since", "expectedWake", "armedAt", "turnOpen", "waiting", "watch", "ready", "autoRounds", "requireApproval", "blocked", "coordinatorApprovals", "review", "reviewRounds", "turnBy"];
/// The restart with its note: `send` runs under the stop's `lifting` mark, taken in one write that looks and takes in
/// the task's lock (of two restarts of the same stop the first wins, the second is refused). Only one who may approve
/// the task makes it: you, or a coordinator under `approve.coordinator yes`. The stop goes once the note is delivered;
/// handed to a restart job, that job takes it away once the agent has it. Not delivered: the stop stays, the task is
/// put back as it was, and the restart can be made again.
pub fn lift<T>(id: &str, note: &str, send: impl FnOnce() -> Res<T>) -> Res<T> {
    if note.trim().is_empty() { crate::fail!("{id}: a restart of a family's stop needs a reduced scope or a question, given as its note."); }
    if !super::coordinator_yes::as_yours() { crate::fail!("{id} is stopped because a family of faults came back a third time: only one who may approve it (the human, or a coordinator under approve.coordinator yes) starts it again."); }
    let mark = format!("{}-{}", crate::clock::now(), std::process::id());
    update(id, |t| {
        if !is_held(t) { crate::fail!("{id}: this stop was already lifted by another restart; nothing was sent."); }
        if t.at(KEY).b("lifting") { crate::fail!("{id}: another restart of this stop is under way; nothing was sent."); }
        let before: Obj = KEPT.iter().map(|k| (k.to_string(), t.at(k).clone())).collect();
        let s = t.obj_mut(KEY); s.put("lifting", mark.clone()); s.put("before", before);
        Ok(Change::Write)
    })?;
    LIFTING.with(|l| *l.borrow_mut() = Some((id.to_string(), mark.clone())));
    let r = send();
    let job = HANDED.with(|h| h.borrow_mut().take()).is_some();
    LIFTING.with(|l| *l.borrow_mut() = None);
    if r.is_ok() && job { return r; } // the restart job delivers the note and ends the stop (`finish`)
    finish(id, &mark, r.is_ok());
    r
}
thread_local! { static HANDED: std::cell::RefCell<Option<String>> = const { std::cell::RefCell::new(None) }; }
/// The restart's note goes with the restart job it starts: that job ends the stop once the agent has it.
pub fn hand_to_job(id: &str) -> Vec<String> { match handed(id) { Some(k) => { HANDED.with(|h| *h.borrow_mut() = Some(k.clone())); vec!["--lift".into(), k] } None => vec![] } }
/// The restart job runs `f` as the restart of the stop marked `mark` (`--lift`), and ends it by how `f` went.
pub fn as_restart<T>(id: &str, mark: &str, ok: impl Fn(&T) -> bool, f: impl FnOnce() -> T) -> T {
    LIFTING.with(|l| *l.borrow_mut() = Some((id.to_string(), mark.to_string())));
    let r = f();
    LIFTING.with(|l| *l.borrow_mut() = None);
    finish(id, mark, ok(&r));
    r
}
/// The note reached the agent: the stop goes. It did not: the stop stays, its mark goes, and the task is put back.
fn finish(id: &str, mark: &str, delivered: bool) {
    let _ = update(id, |t| {
        if t.at(KEY).s("lifting") != mark { return Ok(Change::Keep); }
        let before = t.at(KEY).o("before").cloned().unwrap_or_default();
        if delivered { t.del(KEY); } else { let s = t.obj_mut(KEY); s.del("lifting"); s.del("before"); for (k, v) in before { if v.is_null() { t.del(&k); } else { t.put(&k, v); } } }
        Ok(Change::Write)
    });
}
