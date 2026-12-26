//! A done task stays done: the refusal of a change that would take it to another stage, noted in the task's runner.log.
use super::runner_log;
use super::tasks::Task;
use crate::err::{Error, Res};
use crate::json::*;
use std::panic::Location;

/// `t`: the task as the change would write it. `at`: the code that asked for it.
pub fn refuse(before: &str, t: &Task, at: &Location) -> Res<()> {
    if before != "done" || t.s("stage") == "done" { return Ok(()); }
    let id = t.s("id");
    note(id, &format!("it does not become {}", t.s("stage")), at);
    Err(Error::refused(format!("{id} is done and stays done. To start it again, send it a message (herdr-projects tell {id} \"<text>\") or delegate it.")))
}
/// The one line of a refusal.
pub fn note(id: &str, why: &str, at: &Location) {
    runner_log::note(id, &format!("refused: {id} is done and stays done, {why} (asked at {}:{})", at.file(), at.line()));
}
/// What is refused on sight, before any change: noted, then said in its own words.
#[track_caller]
pub fn refused(id: &str, msg: String) -> Error { note(id, &msg, Location::caller()); Error::new(msg) }
