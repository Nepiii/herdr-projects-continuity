//! Work its agent says ends with nothing for a human to do: `report --state dropped`, from the task's own agent (not
//! reproduced, not a defect, a decision already tracked elsewhere, no request). Nothing is checked, reviewed, pushed or
//! merged, and nothing is closed: the task waits under needs you with the agent's reason (`Dropped: <why>`), its space,
//! worktree and branch kept, until the human (or a coordinator) ends it with `finish` or `report --state done`, which
//! cleans it up as after a merge, or writes to it, which starts it again (actions/talk.rs). docs/task-endings.md.
use super::filing::Report;
use super::shared::{say, Said};
use crate::err::Res;
use crate::flow;
use crate::json::*;
use crate::runner::{runner_alive, spawn_runner};
use crate::store::done_stays::refused;
use crate::store::tasks::{assert_unarchived, one_line, update, Change, Task};

/// Where its agent can still say it: at work, or right after it said it waits (the same turn).
const OPEN: [&str; 2] = ["working", "asks"];
/// Dropped is its agent's last word: its later `ready` or `blocked` is refused until the human writes (their message
/// starts it again and clears the mark: actions/talk.rs), or ends it.
pub fn refuse_after(cur: &Task, r: &Report) -> Res<()> {
    if r.own == "agent" && cur.at("dropped").is_object() && ["done", "asks"].contains(&cur.s("stage")) && ["ready", "blocked"].contains(&r.state.as_str()) {
        return Err(refused(cur.s("id"), format!("{} was dropped: {}. That is final: the human ends it, or a message from them starts it again. Until then, say in your last message what is left.", cur.s("id"), cur.at("dropped").s("msg"))));
    }
    Ok(())
}
/// Dropped by its agent, and waiting for the human to end it (not a dropped task reopened as a chat: its end is the
/// chat's, delegate/reopen_done.rs).
pub fn waits_to_close(t: &Task) -> bool { t.s("stage") == "asks" && t.at("dropped").is_object() && !crate::chat_only::is_chat(t) }
pub fn dropped(cur: &Task, r: &Report) -> Res<Task> {
    let id = cur.s("id");
    if r.own != "agent" {
        if r.own == "reviewer" { crate::fail!("{id} is the task you review: your review finishes when you end your turn."); }
        crate::fail!("dropped is how a task's own agent says its work ends with nothing to do. To close {id} yourself, run: herdr-projects report {id} --state done");
    }
    // One attempt of several is judged beside the others (attempts/): it reports ready, or stops.
    if crate::store::attempts::is_attempt_id(id) { crate::fail!("{id} is one attempt of several: it cannot be dropped. Report it ready, or say in your last message why nothing is left to do."); }
    let why = one_line(&r.msg, 2048);
    if why.trim().is_empty() { crate::fail!("Say why in one line: report {id} --state dropped --msg \"<why nothing is left to do>\""); }
    if cur.s("stage") == "done" { return Err(refused(id, format!("{id} is done already. Say in your last message what is left."))); }
    if waits_to_close(cur) { return Err(refused(id, format!("{id} was dropped already and waits for the human. Say in your last message what is left."))); }
    if !OPEN.contains(&cur.s("stage")) { crate::fail!("{id} is with the board already ({}): it can no longer be dropped. Say in your last message why nothing is left to do.", cur.s("stage")); }
    let t = update(id, |t| {
        assert_unarchived(t)?;
        if !OPEN.contains(&t.s("stage")) { crate::fail!("{} moved on meanwhile ({}): it can no longer be dropped.", t.s("id"), t.s("stage")); }
        flow::ready::cancel(t);
        for k in ["suggest", "mergeIntent", "failure", "watch"] { t.put(k, Value::Null); }
        let now = crate::clock::now();
        t.put("dropped", json!({ "at": now, "msg": why }));
        t.put("summary", why.as_str());
        t.put("msg", format!("Dropped: {why}"));
        t.put("stage", "asks"); t.put("kind", "question"); t.put("turnOpen", false);
        // A wait it said itself, as a `blocked` report is: the end of the turn it says this in is no finish (finish/waiting.rs).
        let n = flow::ready::next_report(t);
        t.put("selfBlocked", now);
        t.put("blocked", json!({ "at": now, "n": n, "kind": "question", "motif": Value::Null, "msg": t.at("msg"), "suggest": Value::Null }));
        Ok(Change::Write)
    })?;
    flow::sidebar::tell_sidebar(&t);
    Ok(t)
}
/// The human (or a coordinator) ends a dropped task: done, with its agent's reason; its space leaves herdr's sidebar
/// as after a merge, once its agent is quiet. Work on its branch stays.
pub fn close(cur: &Task) -> Res<Said> {
    let mark = flow::spaces::tidy_mark(cur, "merged", "");
    let t = update(cur.s("id"), |t| {
        if !waits_to_close(t) { crate::fail!("{} moved on meanwhile ({}): nothing was ended.", t.s("id"), t.s("stage")); }
        if runner_alive(t) { crate::fail!("{} is busy. Try again in a moment.", t.s("id")); }
        for k in ["selfBlocked", "blocked", "suggest"] { t.put(k, Value::Null); }
        t.del("kind");
        let m = format!("Dropped: {}", t.at("dropped").s("msg"));
        t.put("msg", m); t.put("stage", "done"); t.put("turnOpen", false);
        t.put("tidy", mark.clone().unwrap_or(Value::Null));
        Ok(Change::Write)
    })?;
    flow::sidebar::tell_sidebar(&t);
    spawn_runner("cleanup", t.s("id"), &["--merged"]);
    let msg = format!("{}: done, as its agent dropped it", t.s("id"));
    Ok(say(t, msg))
}
