//! A queued task whose herdr session does not run: what it says, and when it goes to another one. A session that is
//! gone (herdr/sessions.rs) at every look for ten minutes will not be back: a task no agent, space or
//! worktree was made for yet goes to the one session that runs, keeping its place in the queue. One that is only stopped
//! keeps its tasks, and so does any session a task has something in. Several run: which one is the human's to say.
use crate::clock::now;
use crate::herdr::{cli::{current_socket, same_socket, session_name}, sessions::{all_running, gone, running}};
use crate::json::*;
use crate::store::tasks::{update, Change, Task};

/// Gone for this long in a row, a session is not one that is being restarted.
pub const BACK_MS: i64 = 10 * 60_000;
/// Since when its session is gone, on a task that waits in it.
pub const SINCE: &str = "sessionGoneAt";

/// Nothing was made for it yet in its session: no space, no agent, no worktree.
fn unstarted(t: &Obj) -> bool { !["workspace", "tab", "pane"].iter().any(|k| t.at("link").b(k)) && !["worktree", "startedAgentAt", "startedOnce", "asleep"].iter().any(|k| t.b(k)) }
/// A task that nothing ties to the session it names: another one may take it.
pub fn free(t: &Obj) -> bool { unstarted(t) && gone(t.at("link").s("socket")) }
/// Why a queued task of this machine cannot start where it is, in words; None: its session runs.
pub fn why(t: &Obj) -> Option<String> {
    let s = t.at("link").s("socket");
    if t.b("archivedAt") || !["queued", crate::after::STAGE].contains(&t.s("stage")) || s.is_empty() || running(s) { return None; }
    if free(t) {
        let up = all_running(&[&current_socket()]);
        if up.is_empty() { return Some("no herdr session is running".into()); }
        if up.len() > 1 { return Some(format!("herdr session {} is gone and several run ({}): stop this task, then delegate it in one of them", session_name(s), up.iter().map(|x| session_name(x)).collect::<Vec<_>>().join(", "))); }
    }
    Some(format!("herdr session {} is not running", session_name(s)))
}
/// Is it to go when its session is gone? Attempts and their task go together: none does once one has started there.
fn movable(t: &Task, every: &[Task]) -> bool {
    let split = t.s("stage") == "attempts";
    if t.b("archivedAt") || !(split || ["queued", crate::after::STAGE].contains(&t.s("stage"))) || !t.at("link").b("socket") || !unstarted(t) { return false; }
    let of = if t.b("attemptOf") { t.s("attemptOf") } else if split { t.s("id") } else { return true };
    every.iter().filter(|c| c.s("attemptOf") == of && same_socket(c.at("link").s("socket"), t.at("link").s("socket"))).all(|c| c.s("stage") == "queued" && unstarted(c))
}
/// Every such task of this machine (`every`: with the attempts), looked at from session `here`, which runs.
pub fn pass(every: &[Task], here: &str) {
    for t in every.iter().filter(|t| movable(t, every)) {
        let from = t.at("link").s("socket");
        let lost = gone(from);
        if !lost && !t.b(SINCE) { continue; }
        // Read again under its lock: another pass, or a start, may have been first.
        let _ = update(t.s("id"), |c| {
            if c.s("stage") != t.s("stage") || c.b("archivedAt") || !unstarted(c) || c.at("link").s("socket") != from { return Ok(Change::Keep); }
            if !lost { c.del(SINCE); return Ok(Change::Write); }
            if !c.b(SINCE) { c.put(SINCE, now()); return Ok(Change::Write); }
            if now() - c.i(SINCE) < BACK_MS { return Ok(Change::Keep); }
            let Ok([to]) = <[String; 1]>::try_from(all_running(&[here, &current_socket()])) else { return Ok(Change::Keep) };
            c.obj_mut("link").put("socket", to);
            c.del(SINCE);
            Ok(Change::Write)
        });
    }
}
