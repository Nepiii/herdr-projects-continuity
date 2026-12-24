//! An ordinary session: a Claude Code that a human sits at, no task's agent nor reviewer, nor anything they run
//! (docs/who-speaks.md). Whatever cannot be told is none. Claude Code says to the commands of its shell tool whether
//! someone is there (`claude -p`: nobody) and its own pid; Codex says neither, so its sessions are never one.
//!
//! A task's is known by its pane, by its folder, and by what the command runs under: each process over it, with the
//! environment it was started with, so that a command that hides its own is known by what started it. Not known: a
//! program an agent opens through herdr in a pane of a space that is no task's.
use super::{said_for, speaker};
use crate::flow::pane_owner::whose;
use crate::json::*;
use crate::leftovers::{ends::worktree, sweep::ended};
use crate::status_words::who::SESSION;
use crate::store::tasks::{list, ListOpts, Task};
use crate::util::{env_set, env_val};
use std::cell::RefCell;
use std::path::Path;

/// A process, and the environment it was started with.
pub type Above = (i32, Vec<(String, String)>);
thread_local! { static ABOVE: RefCell<Option<Vec<Above>>> = const { RefCell::new(None) }; }
/// Tests only: what this command runs under (None: as it is).
pub fn set_above(line: Option<Vec<Above>>) { ABOVE.with(|a| *a.borrow_mut() = line); }

/// The environment a process of this user was started with; nothing for another user's.
fn started_with(pid: i32) -> Vec<(String, String)> {
    let pair = |s: &str| s.split_once('=').map(|(k, v)| (k.to_string(), v.to_string()));
    if cfg!(target_os = "linux") { return std::fs::read(format!("/proc/{pid}/environ")).unwrap_or_default().split(|b| *b == 0).filter_map(|v| pair(&String::from_utf8_lossy(v))).collect(); }
    let out = std::process::Command::new("ps").args(["eww", "-o", "command=", "-p", &pid.to_string()]).output();
    out.map(|o| String::from_utf8_lossy(&o.stdout).split_whitespace().filter_map(pair).collect()).unwrap_or_default()
}
/// A process and the ones it runs under, itself first.
pub fn line_above(pid: i32) -> Vec<Above> { crate::leftovers::procs::line_of(pid).into_iter().map(|p| (p, started_with(p))).collect() }

fn of<'a>(env: &'a [(String, String)], k: &str) -> &'a str { env.iter().find(|(n, _)| n == k).map(|(_, v)| v.as_str()).unwrap_or("") }
/// Started for a task: its id, its report folder or its temporary folder is there (temp.rs).
fn for_a_task(env: &[(String, String)]) -> bool {
    ["HERDR_PROJECTS_ID", "HERDR_PROJECTS_TASK_REPORTS"].iter().any(|k| !of(env, k).is_empty()) || ["TMPDIR", "CLAUDE_CODE_TMPDIR"].iter().any(|k| crate::temp::in_task_folder(Path::new(of(env, k))))
}
/// A task's pane, or one in the space the board opened for a task that has not ended (herdr may give its name again).
fn a_tasks_pane(tasks: &[Task], socket: &str, pane: &str) -> bool {
    let its_space = |t: &Task| { let l = t.at("link"); !ended(t) && l.b("ownsWorkspace") && crate::herdr::cli::same_socket(l.s("socket"), socket) && pane.split(':').next() == Some(l.s("workspace")) };
    !pane.is_empty() && (tasks.iter().any(its_space) || whose(tasks.iter().cloned(), socket, pane).is_some())
}
/// The command runs in a task's worktree (never your own checkout), or in a folder that is gone.
fn in_a_worktree(tasks: &[Task]) -> bool {
    let Ok(here) = std::env::current_dir() else { return true };
    tasks.iter().filter_map(worktree).any(|w| here.starts_with(&w) || std::fs::canonicalize(&w).is_ok_and(|w| here.starts_with(w)))
}

/// The ordinary session that speaks now, as a task keeps it: `by` (its name), `session` (its conversation), `pane`.
pub fn who() -> Option<Value> {
    if said_for() || speaker() != SESSION || env_set("HERDR_PLUGIN_ID") { return None; }
    if !env_set("CLAUDECODE") || env_val("CLAUDE_CODE_SESSION_ATTENDED").as_deref() != Some("1") { return None; }
    let id = env_val("CLAUDE_CODE_SESSION_ID")?; // the task keeps which session it was
    let claude: i32 = env_val("CLAUDE_PID")?.parse().ok()?;
    let line = ABOVE.with(|a| a.borrow().clone()).unwrap_or_else(|| line_above(std::process::id() as i32));
    if !line.iter().any(|(pid, _)| *pid == claude) || line.iter().any(|(_, env)| for_a_task(env)) { return None; }
    let tasks = list(ListOpts { include_archived: true, attempts: true, ..Default::default() });
    let (pane, socket) = (env_val("HERDR_PANE_ID").unwrap_or_default(), crate::herdr::cli::current_socket());
    let over = line.iter().map(|(_, env)| (of(env, "HERDR_PANE_ID"), if of(env, "HERDR_SOCKET_PATH").is_empty() { socket.as_str() } else { of(env, "HERDR_SOCKET_PATH") }));
    let mut panes: Vec<(&str, &str)> = std::iter::once((pane.as_str(), socket.as_str())).chain(over).collect();
    panes.sort(); panes.dedup();
    if in_a_worktree(&tasks) || panes.into_iter().any(|(p, s)| a_tasks_pane(&tasks, s, p)) { return None; }
    Some(json!({ "by": format!("session Claude {}", id.chars().take(8).collect::<String>()), "session": id, "pane": pane }))
}
