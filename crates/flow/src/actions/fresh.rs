//! `retry <id> --fresh`: the task's agent started again in a new conversation, in the same worktree, on the same
//! branch, with the same settings; its first message has the task, where the work stands and what waited for the old
//! one (delegate/fresh.rs). For a conversation that will not start again: `claude --resume` ending at once.
use super::shared::{say, Said};
use crate::err::Res;
use crate::flow;
use crate::json::*;
use crate::runner::{runner_alive, spawn_runner};
use crate::store::tasks::{assert_unarchived, find, update, Change};

/// Why a retry asked for it, in its details.
pub const ASKED: &str = "asked for with retry --fresh";

pub fn retry_fresh(id: &str) -> Res<Said> {
    let cur = find(id)?;
    assert_unarchived(&cur)?;
    let cid = cur.t("id");
    if !flow::task::is_agent_task(&cur) { crate::fail!("{cid} has no agent to start in a new conversation."); }
    if !cur.b("startedAgentAt") { crate::fail!("No agent has been on {cid} yet: delegate it."); }
    if ["done", "queued", "starting", "setup", crate::after::STAGE].contains(&cur.s("stage")) { crate::fail!("{cid} is {}: nothing to start again. Delegate it with --fresh instead.", cur.s("stage")); }
    // An armed merge is cancelled by a reply first (as delegate asks): the new conversation never runs beside it.
    if cur.b("autoMerge") || cur.s("stage") == "merging" { crate::fail!("{cid} is merging, or waits for GitHub's automatic merge. Reply to its agent to cancel that first."); }
    flow::live::assert_live(&cur)?;
    let t = update(&cid, |t| {
        if runner_alive(t) { crate::fail!("{cid} is busy. Try again in a moment."); }
        crate::delegate::fresh::begin(t, ASKED, false);
        crate::finish::rounds::reset(t); // your retry: `review.total` counts afresh
        Ok(Change::Write)
    })?;
    spawn_runner("restart", &cid, &[]);
    Ok(say(t, format!("{cid}: starting its agent again in a new conversation")))
}
