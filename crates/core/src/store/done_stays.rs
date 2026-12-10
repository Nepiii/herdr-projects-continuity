//! A done task stays done: the refusal of a change that would take it to another stage, noted in the task's runner.log.
use super::files::dir_of;
use super::tasks::Task;
use crate::clock::{iso, now};
use crate::err::{Error, Res};
use crate::json::*;
use std::io::Write;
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
    let line = format!("{} refused: {id} is done and stays done, {why} (asked at {}:{})", iso(now()), at.file(), at.line());
    let _ = std::fs::OpenOptions::new().create(true).append(true).open(dir_of(id).join("runner.log")).and_then(|mut f| writeln!(f, "{}", super::tasks::one_line(&line, 2048)));
}
/// What is refused on sight, before any change: noted, then said in its own words.
#[track_caller]
pub fn refused(id: &str, msg: String) -> Error { note(id, &msg, Location::caller()); Error::new(msg) }
