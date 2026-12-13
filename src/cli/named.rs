//! The task a reading (`details`, `show`) names, looked up on every machine (remote/resolve.rs): this machine's, or
//! another machine's, read there. Actions on another machine's task are remote/act.rs's, by its machine first.
use super::flags::Args;
use crate::err::Res;
use crate::json::*;
use crate::remote::resolve::{resolve, Found};

/// The command's words and flags with its task named as found, and where that is. None: not a reading, or no task.
pub fn named(cmd: &str, a: &Args) -> Res<(Vec<String>, Obj, Option<Found>)> {
    let (mut pos, mut flags) = (a.pos.clone(), a.flags.clone());
    if !["details", "show"].contains(&cmd) { return Ok((pos, flags, None)); }
    let by_flag = cmd == "show" && flags.get("task").is_some_and(|v| v.is_string());
    let r = if by_flag { flags.s("task").to_string() } else { pos.get(1).cloned().unwrap_or_default() };
    if r.trim().is_empty() { return Ok((pos, flags, None)); }
    let f = resolve(&r)?;
    // This machine's task named with its machine (as `list` shows it): the rest of the command reads its id.
    if f.machine.is_none() { if by_flag { flags.put("task", f.id.clone()); } else { pos[1] = f.id.clone(); } }
    Ok((pos, flags, Some(f)))
}
