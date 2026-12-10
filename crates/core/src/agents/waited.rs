//! The waits of one turn, added up: the guard against waiting (wait_guard.rs) refuses the command whose sleeps bring the
//! turn past 30 seconds. The totals are in `wait-guard.json` in the task's temporary folder, one for each turn of each
//! conversation (the task's agent and its reviewer have one folder, and a turn's calls may run at one moment: the file
//! is locked while a total is read and written). Claude Code names the conversation and the turn in the hook's input
//! (`session_id`, `prompt_id`: a new one at each prompt, a helper's call has its agent's). Without them, without a
//! task's folder, or with a file it cannot read or write, nothing is refused here.
use super::wait_guard::{LONGEST, MESSAGE};
use super::waits::{readable, waits};
use crate::json::*;
use std::fs::{File, OpenOptions};
use std::io::{Read, Seek, Write};
use std::path::PathBuf;

const NANOS: f64 = 1e9;
/// Why this command, whose own sleeps may run, waits too long in its turn. One that may run is counted.
pub fn refusal(input: &Value, cmd: &str) -> Option<String> {
    let more = (waits(cmd) * NANOS).round() as i64; // whole nanoseconds, the finest the shell sleeps: their sum is exact
    let (session, turn) = (input.s("session_id"), input.s("prompt_id"));
    if more == 0 || session.is_empty() || turn.is_empty() || !readable(cmd) { return None; }
    let (mut f, mut totals) = open("wait-guard.json")?;
    let key = format!("{session}/{turn}");
    let total = totals.i(&key).saturating_add(more);
    if total > (LONGEST * NANOS) as i64 { return Some(format!("Refused: this command brings the waits of this turn to more than 30 seconds. {MESSAGE}")); }
    totals.put(&key, total);
    save(&mut f, totals);
    None
}
/// A file of totals in the task's folder, locked until it is closed.
pub(super) fn open(name: &str) -> Option<(File, Obj)> {
    let mut f = OpenOptions::new().read(true).write(true).create(true).truncate(false).open(folder()?.join(name)).ok()?;
    f.lock().ok()?;
    let totals = read(&mut f)?;
    Some((f, totals))
}
pub(super) fn save(f: &mut File, totals: Obj) -> Option<()> {
    f.rewind().ok()?;
    f.set_len(0).ok()?;
    f.write_all(Value::Object(totals).to_string().as_bytes()).ok()
}
/// The task's temporary folder, as its programs are given it (temp.rs).
fn folder() -> Option<PathBuf> { std::env::var_os("TMPDIR").map(PathBuf::from).filter(|d| crate::temp::in_task_folder(d)) }
/// What is not a list of totals (cut off, written by something else) starts over.
fn read(f: &mut File) -> Option<Obj> {
    let mut text = String::new();
    f.read_to_string(&mut text).ok()?;
    Some(serde_json::from_str(&text).unwrap_or_default())
}
