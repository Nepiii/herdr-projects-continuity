//! Waking a sleeping agent to hand it a text: its space opened again on its worktree, its program started in the same
//! conversation (`claude --resume <id>`: agents' "Reopened by") and let draw its screen, as any start is. What the task
//! said of the turn about to come (the board's own turn, with its counters) is put back before the text goes in, so it
//! goes in as to an agent that never slept, and whatever the agent reports from then on stands. A start that fails
//! leaves it asleep as it was. A reply that finds it asleep goes the way of an exited agent's instead (actions/talk.rs:
//! the restart job), which reopens it the same way; so does a plan's yes (plan/build.rs: `reopen_space`).
use crate::delegate::jobs::{link_pane, root_pane};
use crate::delegate::start_agent_as;
use crate::err::Res;
use crate::flow;
use crate::herdr::cli::HRes;
use crate::herdr::Herdr;
use crate::json::*;
use crate::runner::Guard;
use crate::store::files::board_env;
use crate::store::repos::{cwd_of, folder_of};
use crate::store::tasks::{find, update_wait, Change, Task};
use std::path::Path;

/// The fields of the turn about to come, put back once its program is started again.
const KEPT: [&str; 6] = ["stage", "armedAt", "expectedWake", "turnOpen", "turnBy", "msg"];

/// Its space opened again on its worktree, as herdr answers it; the task is not changed.
pub fn open_space(api: &Herdr, t: &Obj) -> HRes<Value> {
    let root = folder_of(t.s("id"));
    let (wt, label) = (t.s("worktree"), flow::sidebar::space_label(t));
    if !wt.is_empty() && Path::new(wt).exists() { return flow::spaces::opening_worktree(api, &root, || api.worktree_open(&root.display().to_string(), wt, &label)); }
    api.workspace_create(&cwd_of(t).display().to_string(), &label, &board_env())
}
/// Open its space again, its pane the task's own (it no longer sleeps): the space's root pane and the task.
pub fn reopen_space(id: &str) -> Res<(Herdr, Value, Task)> {
    let t = find(id)?;
    let api = flow::task::h(&t);
    let res = open_space(&api, &t)?;
    let p = flow::pane_owner::free_pane(&api, &t, root_pane(&api, &res)?)?;
    let t = update_wait(t.s("id"), 10000, |c| { link_pane(c, &p, "", true); Ok(Change::Write) })?;
    flow::tabs::name_agent_tab(&api, p.s("tab_id"), Some(&t));
    Ok((api, p, t))
}
/// Open its space, start its agent again, then hand it `text`: "sent", or "queued" (a dialog was in its way).
pub fn wake(id: &str, text: &str, wake: Option<Value>, first: bool) -> Res<&'static str> {
    let before = find(id)?;
    let id = before.t("id");
    let kept: Obj = KEPT.iter().map(|k| (k.to_string(), before.at(k).clone())).collect();
    let (api, p, t) = reopen_space(&id)?;
    if let Err(e) = start_agent_as(&id, &mut Guard::free(&id), "", Some(t.s("session")), true) {
        // Asleep again as it was: its new space closed, the task as it was before the start.
        let _ = api.workspace_close(p.s("workspace_id"));
        let _ = update_wait(&id, 10000, |c| { for k in ["asleep", "link"].iter().chain(KEPT.iter()) { c.insert(k.to_string(), before.at(k).clone()); } Ok(Change::Write) });
        return Err(e);
    }
    let t = update_wait(&id, 10000, |c| { for (k, v) in &kept { c.insert(k.clone(), v.clone()); } Ok(Change::Write) })?;
    flow::send::deliver(&t, text, wake, first)
}
