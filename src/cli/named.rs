//! The task a command names, looked up once for every command that takes one (remote/resolve.rs): this machine's, or
//! another machine's, which the command then reaches there (remote/act.rs) or refuses by name.
use super::flags::Args;
use crate::err::Res;
use crate::json::*;
use crate::remote::resolve::{resolve, Found};

/// The commands that only read: a name alone finds the task on another machine for them. Every other command takes
/// another machine's task by its full id (`vm-b:web/108`).
const READS: [&str; 2] = ["details", "show"];
/// The commands whose first word after them is a task (`show` takes it as `--task` too). `pin` finds its own
/// (cli/pins.rs), and a whole project's `archive --done`, `--repo` and `--on` take none.
const TAKES_ID: [&str; 22] = ["tell", "retry", "stop", "archive", "approve", "delegate", "details", "show", "describe", "rename", "start", "pick", "review", "fix", "finish", "merge-then", "clear", "after", "reopen", "restore", "unarchive", "report"];

/// The command's words and flags with its task named as found, and where that is. None: it names no task.
pub fn named(cmd: &str, a: &Args) -> Res<(Vec<String>, Obj, Option<Found>)> {
    let (mut pos, mut flags) = (a.pos.clone(), a.flags.clone());
    let whole = ["archive", "restore", "unarchive"].contains(&cmd) && ["done", "repo", "on"].iter().any(|k| a.flags.has(k));
    if !TAKES_ID.contains(&cmd) || whole { return Ok((pos, flags, None)); }
    let by_flag = cmd == "show" && flags.get("task").is_some_and(|v| v.is_string());
    let r = if by_flag { flags.s("task").to_string() } else { pos.get(1).cloned().unwrap_or_default() };
    if r.trim().is_empty() { return Ok((pos, flags, None)); }
    let f = resolve(&r, READS.contains(&cmd))?;
    // Named with a machine, this one's included: the rest of the command reads the name as found.
    if crate::after::far::split(&r).is_some() || f.machine.is_some() {
        if by_flag { flags.put("task", f.full()); } else { pos[1] = f.full(); }
    }
    Ok((pos, flags, Some(f)))
}
