//! An ordinary session (who_speaks/ordinary.rs) starts a task stopped at the review limit again in your place, under
//! `approve.coordinator yes`: by `tell` and `retry` only, and once between two restarts of yours or of a coordinator, so
//! that no session goes round without you. And what a session that is refused is told.
use super::coordinator_yes::allowed;
use crate::json::*;
use std::cell::Cell;

/// On the task: when a session started it again, until you or a coordinator do.
pub const KEY: &str = "sessionRestart";
thread_local! { static OPEN: Cell<bool> = const { Cell::new(false) }; }
/// While it is held, what runs is a `tell` or a `retry`: the two commands that may.
pub struct Open(bool);
impl Drop for Open { fn drop(&mut self) { OPEN.with(|o| o.set(self.0)); } }
pub fn open() -> Open { Open(OPEN.with(|o| o.replace(true))) }

/// The session that may start this task, stopped at the limit, again now.
pub fn who(t: &Obj) -> Option<Value> {
    if !allowed() || !OPEN.with(|o| o.get()) || t.b(KEY) { return None; }
    crate::who_speaks::ordinary::who()
}
/// Why a restart is refused, with the way that is left: under `approve.coordinator yes` the repo's coordinator.
pub fn refusal(t: &Obj) -> String {
    let (id, limit) = (t.s("id"), super::review_limit::MOTIF);
    if !allowed() { return format!("{id} is stopped at the review limit ({limit}): only the human starts it again."); }
    let why = if t.b(KEY) { "a session already started it again since the human or a coordinator last did" } else { "this command from this session does not start it again" };
    format!("{id} is stopped at the review limit ({limit}): {why}. The repo's coordinator can; tell it yourself, with no command for the human to type: herdr-projects coordinator --project {} tell \"<what to do on {id}>\"", id.split('/').next().unwrap_or_default())
}
