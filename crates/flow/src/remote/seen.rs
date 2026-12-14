//! The board's machines as one command read them, so that it never prints a name that means another machine by the
//! time it is printed. A command names another machine's task by that machine's name (`vm-a:web/1`, `vm-a: proj/1 is
//! archived`). When herdr's registry took a name it read away, gave it to another machine or put it in a clash before
//! the command printed, what it would print is refused instead: taken back, a name in it could reach another task
//! (docs/other-machines.md).
use super::Machine;
use std::cell::RefCell;

thread_local! { static SEEN: RefCell<Vec<Vec<Machine>>> = const { RefCell::new(Vec::new()) }; }
/// At most this many different readings are kept (a board that runs for days reads them again and again).
const KEPT: usize = 8;

/// A command starts: none of its readings yet.
pub fn start() { SEEN.with(|s| s.borrow_mut().clear()); }
/// A reading of the board's machines, kept when it differs from the last one.
pub fn note(all: Vec<Machine>) -> Vec<Machine> {
    SEEN.with(|s| {
        let mut s = s.borrow_mut();
        if s.last() != Some(&all) { s.push(all.clone()); }
        if s.len() > KEPT { s.remove(0); }
    });
    all
}
/// Did this command read a machine of this name: is `label: …` another machine's words?
pub fn was_named(label: &str) -> bool { SEEN.with(|s| s.borrow().iter().flatten().any(|m| m.label == label)) }

/// Each name this command read that does not stand for the same machines in every reading and now.
fn moved(now: &[Machine]) -> Vec<String> {
    let seen = SEEN.with(|s| s.borrow().clone());
    let targets = |r: &[Machine], l: &str| { let mut t: Vec<String> = r.iter().filter(|m| m.label == l).map(|m| m.target.clone()).collect(); t.sort(); t };
    let mut labels: Vec<String> = seen.iter().flatten().map(|m| m.label.clone()).collect();
    labels.sort(); labels.dedup();
    labels.into_iter().filter(|l| !seen.iter().all(|r| targets(r, l) == targets(now, l))).collect()
}
/// The refusal that takes the place of what a command prints, when a machine's name it read stands for another
/// machine now (or for none, or for two). None: every name it read means what it meant.
pub fn changed() -> Option<String> {
    if SEEN.with(|s| s.borrow().is_empty()) { return None; }
    let moved = moved(&super::listed_machines().unwrap_or_default());
    // The names are not said: a machine's name may read as a task's key here.
    (!moved.is_empty()).then(|| "The board's machines changed while this ran: a machine's name it read stands for another machine now, or for none. What it did is done, but what it said is not shown, as a name in it could reach another task: look again (herdr-projects machines, list).".to_string())
}
