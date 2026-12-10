//! The after-merge step run again: by `merge-then <id>`, open to you and to any agent, for a task whose step failed or
//! waits for your OK (or one whose run was cut off), and by itself after a step of the same repo passed, for each of
//! its tasks whose step failed or waits, the oldest merge first. Nothing starts any count again.
use super::run::{go, Mode};
use super::STAGE;
use crate::actions::shared::Said;
use crate::err::Res;
use crate::json::*;
use crate::store::files::marker_alive;
use crate::store::tasks::{find, list, update, Change, ListOpts, Task};

/// Its step failed or waits, and nobody is at work on it: it may run again.
fn waits(t: &Task) -> bool { ["failed", "wait"].contains(&t.at("mergeThen").s("state")) && ["failed", "asks"].contains(&t.s("stage")) }
/// A run that stopped with its process (its stage still `aftermerge`, no live run): it may run again too.
fn cut_off(t: &Task) -> bool { t.s("stage") == STAGE && !marker_alive(t.at("mergeThen").at("job")) }
/// `merge-then <id>`: the task's step queued to run again, in a job of its own.
pub fn merge_then(id: &str) -> Res<Said> {
    let cur = find(id)?;
    let cid = cur.t("id");
    if !cur.at("mergeThen").is_object() { crate::fail!("{cid} has no after-merge step to run again: its merge ran none."); }
    if cur.at("mergeThen").s("state") == "done" && cur.s("stage") == "done" { crate::fail!("{cid}: its after-merge step is done already."); }
    // Its check on main has not handed over: the step runs after it, never beside it. One that started and stopped
    // with its process is started again, and hands over as ever.
    if cur.s("stage") == STAGE && cur.at("mergeThen").s("main") == "pending" {
        if !cur.at("mergeThen").at("mainJob").is_object() || marker_alive(cur.at("mergeThen").at("mainJob")) { crate::fail!("{cid}: its check on main has not run yet; its after-merge step runs right after it."); }
        let (c, b) = (cur.at("mergeThen").t("commit"), crate::sync::main_branch(&crate::store::repos::folder_of(&cid), &cur));
        crate::runner::spawn_runner("maincheck", &cid, &[&c, &b]);
        return Ok(Said { task: cur.clone(), msg: format!("{cid}: its check on main runs again, then its after-merge step") });
    }
    if cur.s("stage") == STAGE && !cut_off(&cur) { crate::fail!("{cid}: its after-merge step is running."); }
    if !waits(&cur) && !cut_off(&cur) { crate::fail!("{cid} is {}: its next merge runs its after-merge step. Nothing was run.", if cur.s("stage").is_empty() { "not merged" } else { cur.s("stage") }); }
    let t = update(&cid, |t| {
        if !waits(t) && !cut_off(t) { crate::fail!("{} changed meanwhile. Nothing was run.", t.s("id")); }
        t.put("stage", STAGE);
        let m = format!("Merged · after-merge step running again (run {})", t.at("mergeThen").i("runs") + 1);
        t.put("msg", m); t.put("failure", Value::Null); t.del("kind"); t.del("suggest");
        if t.at("blocked").s("by") == "board" { t.put("blocked", Value::Null); }
        t.obj_mut("mergeThen").put("state", "running");
        Ok(Change::Write)
    })?;
    crate::runner::spawn_runner("mergethen", &cid, &[]);
    Ok(Said { task: t, msg: format!("{cid}: its after-merge step runs again") })
}
/// The job `merge-then` starts (jobs.rs).
pub fn job(id: &str) {
    let Some(t) = crate::store::tasks::get(id) else { return };
    if t.s("stage") != STAGE { return; }
    let Ok(t) = update(id, |t| { if t.s("stage") != STAGE { return Ok(Change::Keep); } t.obj_mut("mergeThen").put("job", crate::store::files::marker()); Ok(Change::Write) }) else { return };
    go(&t, Mode::Asked, false);
}
/// A step of `done`'s repo passed: each other task of it whose step failed or waits runs it again, the oldest merge
/// first. Only done changes it.
pub fn after_done(done: &Task) {
    let mut others: Vec<Task> = list(ListOpts::default()).into_iter().filter(|t| t.s("repo") == done.s("repo") && t.s("id") != done.s("id") && !t.b("archivedAt") && waits(t)).collect();
    others.sort_by_key(|t| t.i("mergedAt"));
    for t in others {
        go(&t, Mode::Auto, false);
    }
}
