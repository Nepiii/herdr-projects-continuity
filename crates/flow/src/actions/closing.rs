//! Who may end a task, and who may close the space of one that waits: a task is closed and cleaned up only when it is
//! truly finished (docs/task-endings.md). `finish` and `report --state done` are the human's or a coordinator's, never
//! a task's session; `archive` and `clear` of a task that waits (for you, for your yes, after a failure) are the
//! human's, or a coordinator's under `approve.coordinator yes`.
use crate::err::Res;
use crate::finish::coordinator_yes::{as_yours, by_coordinator, SETTING};
use crate::json::*;

/// The stages of a task that waits for someone: not at work, not to do, not done. A task waiting its turn after others
/// (`after`) is in line, not waiting for a person.
pub const WAITS: [&str; 8] = ["stopped", "nosummary", "asks", "reviewneeds", "plan", "approval", "failed", "pick"];
pub fn waits(t: &Obj) -> bool { WAITS.contains(&t.s("stage")) }
/// `finish`, `report --state done` of a task an agent works on: the human's, or a coordinator's. A task with no agent
/// has no space to close: anyone tracks it. `what`: the words for what did not happen.
pub fn may_end(id: &str, what: &str) -> Res<()> {
    if crate::who_speaks::you() || by_coordinator() { return Ok(()); }
    crate::refuse!("{id} was not {what}: only the human, or a coordinator, ends a task. Say in your last message what is left. Nothing was changed.")
}
/// `archive`, `clear` of a task that waits: the human's, or a coordinator's under `approve.coordinator yes`.
pub fn may_close(t: &Obj, what: &str) -> Res<()> {
    if !waits(t) || as_yours() { return Ok(()); }
    crate::refuse!("{} was not {what}: it waits ({}), and its space stays open until it is finished. Only the human closes a task that waits, or a coordinator under {SETTING} yes. Nothing was changed.", t.s("id"), crate::shown::states::standing(&row_of(t)))
}
/// Enough of a row for its words: where it stands.
fn row_of(t: &Obj) -> Obj { crate::flow::live::saved(t) }
