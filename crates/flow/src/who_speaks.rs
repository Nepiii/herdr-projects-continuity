//! Who speaks: whether a message or a command comes from the human or from an agent's session. Only the human starts a
//! task's counts again or gives a limit once more. It is the human's where a key of the board did it, or where it was
//! run in a terminal in no agent's session. Anything else is a session's, also where nothing says who it is, as for a
//! text typed in a task's pane (hook.rs, finish/turn_ended.rs).
use crate::json::*;
use crate::status_words::who::{COORDINATOR, SESSION, YOU};
use crate::store::measures::requests::{self, By};
use crate::store::tasks::{list, ListOpts, Task};
use std::cell::Cell;

pub mod ordinary;

/// What Claude Code (the first two) and Codex set for the commands their shell tool runs, on macOS
/// (docs/who-speaks.md).
const MARKERS: [&str; 3] = ["CLAUDECODE", "AI_AGENT", "CODEX_THREAD_ID"];
thread_local! { static AS: Cell<Option<&'static str>> = const { Cell::new(None) }; }
thread_local! { static TERMINAL: Cell<Option<bool>> = const { Cell::new(None) }; }

/// While it is held, what this thread does is said to be somebody's.
pub struct Said { previous: Option<&'static str>, _resolution: Option<requests::Said> }
impl Drop for Said { fn drop(&mut self) { AS.with(|a| a.set(self.previous)); } }
/// A key of the board: the human's.
pub fn by_key() -> Said { Said { previous: AS.with(|a| a.replace(Some(YOU))), _resolution: Some(requests::by(By::Jean)) } }
/// Asked by another machine, which says who speaks there (`speaker`); one that says nothing: a session.
pub fn from_afar(by: &str) -> Said { Said { previous: AS.with(|a| a.replace(Some([YOU, COORDINATOR].into_iter().find(|w| *w == by).unwrap_or(SESSION)))), _resolution: None } }

/// Attribute a task change only from a command, a board action or a message with a known sender.
pub fn resolution(sender: &str) -> requests::Said {
    requests::by(match sender {
        YOU => By::Jean,
        COORDINATOR if crate::finish::coordinator_yes::delegated() => By::Coordinator,
        _ => By::Stale,
    })
}

/// Who speaks now: "you", "coordinator" or "session".
pub fn speaker() -> &'static str {
    if let Some(w) = AS.with(|a| a.get()) { return w; }
    let (pane, socket) = (crate::util::env_val("HERDR_PANE_ID").unwrap_or_default(), crate::herdr::cli::current_socket());
    let home = crate::coordinator::state::home(&socket);
    if crate::autopilot::turn::coordinator_of(&pane, &socket).is_some() || std::env::current_dir().is_ok_and(|d| d.starts_with(&home)) { return COORDINATOR; }
    if MARKERS.iter().any(|m| crate::util::env_set(m)) || !terminal() { return SESSION; }
    let tasks = || list(ListOpts { include_archived: true, attempts: true, ..Default::default() });
    if !pane.is_empty() && crate::flow::pane_owner::whose(tasks(), &socket, &pane).is_some() { SESSION } else { YOU }
}
/// The human speaks.
pub fn you() -> bool { speaker() == YOU }
/// Is it said who speaks (a key of the board, another machine), and not read from what runs here?
fn said_for() -> bool { AS.with(|a| a.get()).is_some() }
/// Is a terminal attached to this process? Codex's and Claude Code's shell tools, a service and a command over SSH have
/// none.
fn terminal() -> bool { TERMINAL.with(|t| t.get()).unwrap_or_else(|| std::fs::File::open("/dev/tty").is_ok()) }
/// Tests only: a terminal is attached, or is not (None: as it is).
pub fn set_terminal(on: Option<bool>) { TERMINAL.with(|t| t.set(on)); }

/// The counts of a task's own rounds, at 0.
pub fn start_counts(t: &mut Task) { for k in ["checkFails", "reviewRounds", "prRounds", "syncRepairs", crate::finish::risk_review::ROUNDS] { t.put(k, 0); } }
