//! What herdr showed during one pass of the board's tick: inside `during`, a look at one pane (`pane get`) or at the
//! agent in it (`agent get <pane>`) is answered from one `pane list` and one `agent list` of that herdr session, taken
//! at the first look. The tick looks at every task's and every coordinator's pane, several times each: one herdr
//! command per look was a dozen programs started every second. Any other command that may change something (a
//! write, a start, a key sent) forgets what was seen, and what was seen is never older than a second, so a step
//! that waits for a pane to change still sees it change.
use super::cli::{args, run, HRes};
use crate::json::*;
use std::cell::RefCell;
use std::collections::HashMap;
use std::time::{Duration, Instant};

const FRESH: Duration = Duration::from_millis(1000);
#[derive(Default)]
struct Seen { depth: u32, lists: HashMap<(String, &'static str), (Instant, Option<Vec<Value>>)> }
thread_local! { static SEEN: RefCell<Seen> = RefCell::new(Seen::default()); }

/// Runs `f` with looks at panes and agents answered from one list each.
pub fn during<T>(f: impl FnOnce() -> T) -> T {
    SEEN.with(|s| s.borrow_mut().depth += 1);
    struct Out;
    impl Drop for Out { fn drop(&mut self) { SEEN.with(|s| { let mut s = s.borrow_mut(); s.depth -= 1; if s.depth == 0 { s.lists.clear(); } }); } }
    let _out = Out;
    f()
}
/// Commands that only read: they leave what was seen as it is.
fn reads(args: &[String]) -> bool { matches!(args.get(1).map(String::as_str), Some("get" | "list" | "read" | "layout" | "status" | "process-info")) }
/// Called for every herdr command: one that may change something forgets what was seen.
pub fn ran(args: &[String]) { if !reads(args) { SEEN.with(|s| { if let Ok(mut s) = s.try_borrow_mut() { s.lists.clear(); } }); } }
/// One list of this session (`agent` or `pane`), taken once while it is fresh. None: not inside `during`, or herdr did
/// not list.
pub fn list(socket: Option<&str>, what: &'static str) -> Option<Vec<Value>> {
    let key = (socket.unwrap_or("").to_string(), what);
    let kept = SEEN.with(|s| { let s = s.borrow(); if s.depth == 0 { return Err(()); } Ok(s.lists.get(&key).filter(|(at, _)| at.elapsed() < FRESH).map(|(_, l)| l.clone())) });
    match kept { Err(()) => None, Ok(Some(l)) => l, Ok(None) => {
        let field = if what == "agent" { "agents" } else { "panes" };
        let l = run(socket, &args(&[what, "list"]), 30000, "").ok().map(|r| r.arr(field).to_vec());
        SEEN.with(|s| { s.borrow_mut().lists.insert(key, (Instant::now(), l.clone())); });
        l
    } }
}
/// A pane id (`w3:p2`), not an agent's name: the only target a list answers for.
fn pane_id(target: &str) -> bool { target.contains(':') }
/// The agent in a pane as `agent get` gives it, from the list: None when not inside `during` (ask herdr itself).
pub fn agent(socket: Option<&str>, pane: &str) -> Option<HRes<Option<Value>>> {
    if !pane_id(pane) { return None; }
    let l = list(socket, "agent")?;
    Some(Ok(l.into_iter().find(|a| a.s("pane_id") == pane)))
}
/// A pane as `pane get` gives it, from the list: None when not inside `during` (ask herdr itself).
pub fn pane(socket: Option<&str>, id: &str) -> Option<Option<Value>> {
    if !pane_id(id) { return None; }
    let l = list(socket, "pane")?;
    Some(l.into_iter().find(|p| p.s("pane_id") == id))
}
