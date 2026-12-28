//! A task at work whose agent is not there: its terminal is gone, or its program has exited. `retry` starts the agent
//! again, in the same conversation when it can be resumed (delegate/jobs.rs: the restart job).
use super::shared::{say, Said};
use crate::err::Res;
use crate::flow;
use crate::json::*;
use crate::runner::{runner_alive, spawn_runner};
use crate::store::tasks::{update, Change, Task};

/// What its row says is "The agent's terminal is gone" (herdr saw it go: hook/reconcile.rs) or "The agent has exited".
pub fn gone(t: &Task) -> bool {
    if t.s("stage") != "working" || !flow::task::is_agent_task(t) || t.b("archivedAt") { return false; }
    if t.at("last").b("gone") { return true; }
    let live = flow::live::live_of(t, &flow::live::read_session(t.at("link").s("socket")), &crate::herdr::cli::current_socket());
    let show = crate::state::show(t, &live, crate::clock::now());
    show.exited || show.gone
}
/// Start it again, with nothing said to it but to go on.
pub fn start_again(id: &str) -> Res<Said> {
    let t = update(id, |t| { if runner_alive(t) { crate::fail!("{id} is busy. Try again in a moment."); } t.put("msg", "Starting the agent again"); Ok(Change::Write) })?;
    spawn_runner("restart", id, &[]);
    Ok(say(t, format!("{id}: starting its agent again")))
}
