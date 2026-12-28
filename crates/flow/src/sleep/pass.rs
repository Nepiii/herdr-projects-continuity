//! The sleep pass, run with the housekeeping pass: each task that waits, whose agent has been at rest (herdr says idle or
//! done, and its state has not changed since) for `agents.sleepAfter`, has its space closed when nothing else runs in it
//! by the clean-up's rules (beside its agent: busy.rs; in another of its panes). Its link to that space goes into
//! `asleep`, so no herdr id that may be handed out again is read for it while it sleeps.
use crate::clock::now;
use crate::delegate::resumable;
use crate::flow;
use crate::herdr::cli::same_socket;
use crate::herdr::Herdr;
use crate::json::*;
use crate::runner::runner_alive;
use crate::store::inbox::pending_text;
use crate::store::repos::folder_of;
use crate::store::retries::waiting_of;
use crate::store::settings::{lookup::setting, values::ms};
use crate::store::tasks::{get, update_wait, Change, Task};

/// The stages a task waits in with its agent on it: it asks or reports a wait (any kind), waits for your yes to merge
/// or to its plan, or was delegated again to go on after other tasks (`--after`), its agent kept from its round before.
pub const WAITS: [&str; 4] = ["asks", "approval", "plan", "after"];

/// `agents.sleepAfter` in ms; 0: agents never sleep.
pub fn after() -> i64 { ms(setting("agents.sleepAfter", None).as_str().unwrap_or("")).max(0) }

/// Every task of this herdr session that may sleep is looked at; the ones at rest long enough are put to sleep.
pub fn sleep_pass(tasks: &[Task], socket: &str) {
    let after = after();
    if after <= 0 { return; }
    for t in tasks.iter().filter(|t| may_sleep(t, socket)) { if let Some(t) = get(t.s("id")) { if may_sleep(&t, socket) { look(&t, after); } } }
}
/// It waits, its agent is in a space of its own (no attempt, no reviewer beside it), nothing of the board's runs for it
/// or waits to be sent to it, and its conversation can be opened again.
pub fn may_sleep(t: &Task, socket: &str) -> bool {
    let l = t.at("link");
    // A plan writer of another program has a tab of its own beside the task's agent (plan/build.rs: `home`): not this.
    WAITS.contains(&t.s("stage")) && !t.at("plan").b("home") && l.b("pane") && l.b("workspace") && l.b("ownsWorkspace") && !l.at("reviewer").b("pane") && !t.b("asleep")
        && !t.b("archivedAt") && !t.b("attemptOf") && t.arr("attempts").is_empty() && same_socket(l.s("socket"), socket) && !runner_alive(t)
        && waiting_of(t).is_none() && !t.b("mergeIntent") && !t.b("autoMerge") && pending_text(t.s("id")).is_empty() && resumable(t)
}
/// Since when its agent has been at rest, as far as the board has seen: herdr's state change count stood still since.
fn look(t: &Task, after: i64) {
    let api = flow::task::h(t);
    let pane = t.at("link").t("pane");
    let Ok(Some(a)) = api.agent_get(&pane) else { return };
    let at_rest = ["idle", "done"].contains(&a.s("agent_status"));
    let sig = text(a.at("state_change_seq"));
    let rest = t.at("rest");
    let from = if at_rest && rest.s("sig") == sig && rest.has("at") { rest.i("at") } else { now() };
    if !at_rest || rest.s("sig") != sig {
        let v = if at_rest { json!({ "sig": sig, "at": from }) } else { Value::Null };
        let _ = update_wait(t.s("id"), 10000, |c| { if *c.at("rest") == v { return Ok(Change::Keep); } c.put("rest", v.clone()); Ok(Change::Write) });
        return;
    }
    if now() - from < after || !free(&api, t, &pane, a.s("agent")) { return; }
    put_to_sleep(t, &api, &|| still(&api, t, &pane, &sig));
}
/// Looked at again right before its space closes. Its other panes first, its own agent and what runs beside it last,
/// so nothing that starts while the others are looked at goes unseen: at rest with nothing changed since, and no
/// command beside it.
fn still(api: &Herdr, t: &Task, pane: &str, sig: &str) -> bool {
    if !others_idle(api, t, pane) { return false; }
    let Ok(Some(a)) = api.agent_get(pane) else { return false };
    ["idle", "done"].contains(&a.s("agent_status")) && text(a.at("state_change_seq")) == sig && api.pane_childless(pane, a.s("agent"))
}
/// Nothing runs in its space but its agent and the agent's own helpers.
fn free(api: &Herdr, t: &Task, pane: &str, kind: &str) -> bool { others_idle(api, t, pane) && api.pane_childless(pane, kind) }
/// No agent and nothing at work in any other pane of its space.
fn others_idle(api: &Herdr, t: &Task, pane: &str) -> bool { idle_but(api, t.at("link").s("workspace"), pane) }
/// No agent and nothing at work in any pane of `workspace` but `pane` ("": in none at all).
pub fn idle_but(api: &Herdr, workspace: &str, pane: &str) -> bool {
    let Ok(ps) = api.panes(Some(workspace)) else { return false };
    ps.iter().filter(|p| p.s("pane_id") != pane).all(|p| api.agent_get(p.s("pane_id")).map(|a| a.is_none()).unwrap_or(false) && api.pane_idle(p.s("pane_id")))
}
/// Read again under the lock (it still waits as it did, nothing started since), its link set aside, its agent looked at
/// once more (`still`), then its space closed. One that moved meanwhile, or a space herdr did not close, is its own again.
fn put_to_sleep(t: &Task, api: &Herdr, still: &dyn Fn() -> bool) {
    let (stage, armed) = (t.at("stage").clone(), t.at("armedAt").clone());
    let mut link = Value::Null;
    let r = update_wait(t.s("id"), 10000, |c| {
        if *c.at("stage") != stage || *c.at("armedAt") != armed || c.b("asleep") || runner_alive(c) || !pending_text(c.s("id")).is_empty() { return Ok(Change::Keep); }
        link = c.at("link").clone();
        c.put("asleep", json!({ "at": now(), "link": link }));
        c.put("link", json!({ "socket": link.at("socket"), "ownsWorkspace": true }));
        c.del("rest");
        Ok(Change::Write)
    });
    if r.is_err() || link.is_null() { return; }
    let closed = if still() { api.workspace_close(link.s("workspace")).map(|_| true).or_else(|e| if e.code.contains("not_found") { Ok(false) } else { Err(e) }) } else { Err(crate::herdr::HerdrError { code: "moved".into(), message: "it moved".into() }) };
    match closed {
        Ok(true) => flow::spaces::close_repo_space(api, &folder_of(t.s("id"))),
        Ok(false) => {}
        Err(_) => { let _ = update_wait(t.s("id"), 10000, |c| { if !c.b("asleep") || c.b("link") && c.at("link").b("pane") { return Ok(Change::Keep); } c.put("link", link.clone()); c.del("asleep"); Ok(Change::Write) }); }
    }
}
