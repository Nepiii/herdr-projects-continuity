//! Whose agent runs in a herdr pane: herdr hands a closed pane's id to the next pane opened in its space, so a task's
//! saved pane id names its agent (or its reviewer) only while the terminal in that pane is one it was seen in. A done
//! task's old pane id given to a coordinator is the coordinator's, not the task's, and so is a pane a coordinator runs
//! in now, in the terminal saved with it, whatever a task has on record. The pane the board starts a task's agent in is
//! one of its own in its working folder, never one a restart of herdr left with another shell or program in it.
use super::live::{owns_pane, terminals};
use crate::herdr::cli::HRes;
use crate::herdr::Herdr;
use crate::hook::same_dir;
use crate::store::files::board_env;
use crate::store::repos::cwd_of;
use crate::json::*;
use crate::leftovers::sweep::ended;
use crate::store::tasks::Task;

/// The terminal in a pane now, "" when herdr cannot say.
pub fn terminal_of(socket: &str, pane: &str) -> String {
    if pane.is_empty() { return String::new(); }
    Herdr::new(Some(socket.into())).pane_get(pane).map(|p| p.t("terminal_id")).unwrap_or_default()
}
/// Is the pane with terminal `term` ("" when herdr cannot say) still the task's agent's? A terminal it was never seen
/// in is another's. Once its agent has ended (done, archived), only a terminal it was seen in counts: nothing looks
/// after an ended task's link, so its pane id has most likely gone to someone else.
pub fn agents_pane(t: &Task, term: &str) -> bool {
    if !ended(t) { return owns_pane(t, &json!({ "terminal_id": term })); }
    !term.is_empty() && terminals(t).iter().any(|k| k == term)
}
/// Is pane (or agent) `p`, as herdr lists it, in the task's working folder: its shell's or its program's folder, as the
/// hook requires of a reading (hook.rs: `on_pane`)? One herdr says nothing of is.
pub fn in_folder(t: &Task, p: &Value) -> bool {
    if p.s("cwd").is_empty() && p.s("foreground_cwd").is_empty() { return true; }
    let dir = cwd_of(t);
    same_dir(p.s("cwd"), &dir) || same_dir(p.s("foreground_cwd"), &dir)
}
/// Is pane `p` the task's to start its agent in, or to hand text to: a terminal its agent was seen in, in its working
/// folder, no coordinator's. After herdr restarted, a task's pane id can come back with another terminal, with its shell
/// in the home folder, even with another conversation in it (PRJ-106, MNG-10): none of those is the task's.
pub fn task_pane(t: &Task, p: &Value) -> bool {
    owns_pane(t, p) && in_folder(t, p) && !coordinators_pane(t.at("link").s("socket"), p.s("pane_id"), p.s("terminal_id"))
}
/// The task's saved pane, while it is the task's (`task_pane`). So is one whose terminal is new to it while a program
/// runs there in its folder: its own agent after herdr restarted, before a reading adopted that terminal (hook.rs).
pub fn saved_pane(api: &Herdr, t: &Task) -> Option<Value> {
    let id = t.at("link").s("pane");
    if id.is_empty() { return None; }
    let p = api.pane_get(id)?;
    if task_pane(t, &p) { return Some(p); }
    let mine = in_folder(t, &p) && !coordinators_pane(t.at("link").s("socket"), id, p.s("terminal_id"));
    (mine && api.agent_get(id).ok().flatten().is_some_and(|a| in_folder(t, &a))).then_some(p)
}
/// A pane to start the task's agent in, from the root pane of a space herdr opened for it again: that one while it is
/// a free shell in the task's folder, else a new one beside it, there. herdr answers a worktree already open with its
/// space as it is, and that root pane may be the one a restart left with a shell elsewhere or another program in it.
pub fn free_pane(api: &Herdr, t: &Task, root: Value) -> HRes<Value> {
    if in_folder(t, &root) && matches!(api.agent_get(root.s("pane_id")), Ok(None)) { return Ok(root); }
    api.pane_split(root.s("pane_id"), &cwd_of(t).display().to_string(), "right", &board_env())
}
/// The same for its reviewer: the terminal saved with the reviewer's link. A link saved without one (an older version)
/// counts while the task has not ended.
pub fn reviewers_pane(t: &Task, term: &str) -> bool {
    let r = t.at("link").at("reviewer");
    if !term.is_empty() && r.b("terminal") { return r.s("terminal") == term; }
    !ended(t)
}
/// Is pane `pane`, with terminal `term`, a coordinator's now: its saved pane, in the terminal saved with it? herdr never
/// hands a terminal id out again, so no task's agent runs there, whatever pane and terminal a task has on record.
pub fn coordinators_pane(socket: &str, pane: &str, term: &str) -> bool {
    if pane.is_empty() || term.is_empty() { return false; }
    crate::coordinator::state::all(socket).into_iter().any(|co| crate::coordinator::state::get(&co).map(|c| c.s("pane") == pane && c.s("terminal") == term).unwrap_or(false))
}
/// The task among `tasks` whose agent or reviewer runs in pane `pane` of herdr session `socket` now, and as which.
/// herdr is asked for the pane's terminal once, and only when a task names the pane. A coordinator's pane is no task's.
pub fn whose(tasks: impl IntoIterator<Item = Task>, socket: &str, pane: &str) -> Option<(Task, &'static str)> {
    if pane.is_empty() { return None; }
    let mut term: Option<String> = None;
    let mut now = || term.get_or_insert_with(|| terminal_of(socket, pane)).clone();
    let found = tasks.into_iter().find_map(|t| {
        let l = t.at("link");
        if !crate::herdr::cli::same_socket(l.s("socket"), socket) { return None; }
        if l.s("pane") == pane && agents_pane(&t, &now()) { return Some((t, "agent")); }
        if l.at("reviewer").s("pane") == pane && reviewers_pane(&t, &now()) { return Some((t, "reviewer")); }
        None
    })?;
    (!coordinators_pane(socket, pane, &now())).then_some(found)
}
