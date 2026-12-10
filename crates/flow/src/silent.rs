//! A silent session: a coordinator or a task's agent the board sent something to (an event, a message, the task itself)
//! that has taken no turn for `board.silentAfter` (15 minutes). Run by the keeper's tick, in each herdr session for its
//! own: it is told again what waits for it (a message that starts with `Board:`), started if it sleeps, twice at most for
//! the same wait, then the task needs you with the reason. Never told again: one in a turn, a task that waits for you, in
//! the queue or after another, one its provider's usage limit stopped. agent.rs, coordinator.rs; docs/silent.md.
pub mod agent;
pub mod coordinator;
use crate::json::*;

/// How often a session is told again for the same wait.
pub const MOST: i64 = 2;
/// What its task says when that did not help.
pub use crate::store::tasks::SILENT_SESSION_REASON as REASON;
/// How long without a turn (ms); 0: never told again.
pub fn after() -> i64 { crate::store::settings::values::ms(crate::store::settings::lookup::setting("board.silentAfter", None).as_str().unwrap_or("")) }
/// This program's provider is at a usage limit that has not reset yet (any task's stop says so).
fn at_limit(rows: &[Obj], agent: &str, now: i64) -> bool {
    let p = crate::limits::usage::provider_of(agent);
    rows.iter().filter_map(crate::limits::usage::of).any(|u| u.provider == p && u.resets_at.is_some_and(|r| r > now))
}
/// Its coordinator gave no sign of life for this task's event, and the task still stands where it did.
pub use crate::store::tasks::silent_coordinator as flagged;
pub fn tick(socket: &str, rows: &[Obj], now: i64) {
    // Its task has gone on since: a mark of then is no mark of the next time it stands there.
    for t in rows.iter().filter(|t| t.at("silentCo").is_object() && !flagged(t)) { let _ = crate::store::tasks::update(t.s("id"), |t| { if !flagged(t) { t.del("silentCo"); } Ok(crate::store::tasks::Change::Write) }); }
    let after = after();
    if after > 0 { for t in rows { agent::look(t, rows, now, after); } }
    for co in crate::coordinator::state::all(socket) { coordinator::look(&co, rows, now, after); }
}
