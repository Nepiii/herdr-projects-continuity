//! Carrying on a task its provider's usage limit stopped (limits/usage.rs): its agent is told the limit stopped it, to
//! look at where things stand (its folder, its git history, GitHub) before it repeats anything that reaches outside,
//! then to carry on. The retry key does it, and the board itself once the limit has reset (limits/usage_tick.rs).
use super::shared::{say, Said};
use super::talk::tell;
use crate::clock::now;
use crate::err::Res;
use crate::flow;
use crate::json::*;
use crate::limits::usage::{of, UsageStop};
use crate::store::tasks::{find, get, update_wait, Change};

/// What the agent is told when it carries on after a usage limit.
pub fn recovery_note(u: &UsageStop, by_board: bool) -> String {
    format!("You were stopped by your provider's usage limit ({}: {}), not by anything you did. {} Before you repeat anything that reaches outside your working folder (a push, a pull request, a comment, a message, a deploy), check where things stand: your working folder, its git history, and GitHub (the task's branch and its pull request). Some of it may already be done. Then carry on with the task where you left off.",
        u.provider, u.limit, if by_board { "The limit has reset." } else { "The human said to carry on." })
}
/// Carry on a task a usage limit stopped. `by_board`: the board does it after the reset, and marks it
/// (`usageContinued`) so that the next one waits until this one is seen at work again.
pub fn continue_after_limit(id: &str, by_board: bool) -> Res<Said> {
    let cur = find(id)?;
    let cid = cur.t("id");
    let Some(u) = of(&cur) else { crate::fail!("{cid} was not stopped by a usage limit.") };
    let words = flow::send::with_tail(&cur, &recovery_note(&u, by_board));
    // Marked first: a task the board could not tell is not tried again every second, only after its next stop.
    if by_board { update_wait(&cid, 10000, |t| { t.put("usageContinued", json!({ "at": now(), "provider": u.provider, "limit": u.limit })); Ok(Change::Write) })?; }
    let out = tell(&cid, &words, false).inspect_err(|e| { let _ = update_wait(&cid, 10000, |t| { t.obj_mut("usageContinued").put("failed", e.msg.clone()); Ok(Change::Write) }); })?;
    let t = get(&cid).unwrap_or_else(|| out.task.clone());
    let msg = if out.msg.starts_with("queued") { out.msg.clone() } else { format!("{cid}: told the agent to continue after its {} {}", u.provider, u.limit) };
    Ok(say(t, msg))
}
