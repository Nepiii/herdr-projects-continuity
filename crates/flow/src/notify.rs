//! Telling you that a task needs you, is ready to approve, or failed: the `board.notify` setting. `bell` rings the
//! terminal bell where a board is open; a command is run once per event, with the task's id, its title and what
//! happened in its environment; `none` does neither. A task another machine's board listens to is told there
//! (notify/far.rs).
pub mod far;
pub mod told;

use crate::clock::now;
use crate::json::*;
use crate::store::attempts::attempts_of;
use crate::store::settings::lookup::setting_text;
use crate::store::tasks::{update, Change};

/// What happened, from where the task stands; "" for a task nobody needs to hear about.
pub fn event_of(t: &Obj) -> &'static str { if crate::silent::flagged(t) { "needs you" } else { event_at(t) } }
/// The same, its silent coordinator (silent.rs) left out.
pub fn event_at(t: &Obj) -> &'static str {
    if t.b("archivedAt") { return ""; }
    let st = t.s("stage");
    // Its agent waits for someone else (a client, a colleague): nothing for you to hear about.
    if st == "asks" && t.s("kind") == "other" { return ""; }
    // Stopped by its provider's usage limit: said once for all of them on top of the board, never one by one; nor one
    // that waits on another task that stopped (after.rs: `afterHeld`).
    if crate::limits::usage::of(t).is_some() { return ""; }
    if crate::finish::review_limit::stopped(t) { return "needs you"; }
    if ["asks", "reviewneeds", "plan", "pick"].contains(&st) || (st == "stopped" && t.b("limitStop")) || (st == "after" && t.b("afterBlocked")) { return "needs you"; }
    if st == "attempts" { return if attempts_of(t).iter().any(|c| ["asks", "reviewneeds"].contains(&c.s("stage")) && c.s("kind") != "other") { "needs you" } else { "" }; }
    if st == "failed" || st == "nosummary" { return "failed"; }
    if crate::silent::agent::gave_up(t) { return "needs you"; }
    if st == "approval" { return if t.b("failure") || t.b("prFailure") || t.b("syncBlocked") { "needs you" } else { "ready to approve" }; }
    ""
}
fn noted(t: &Obj, event: &str) -> bool { t.at("notice").s("event") == event && (event.is_empty() || t.at("notice").s("stage") == t.s("stage")) }
/// An event left open for another machine's board that none claimed in time, or claimed by one that never said it
/// told it (it went away, or its answer was lost and it never asked again): this machine tells it after all.
fn overdue(t: &Obj, at: i64) -> bool {
    let n = t.at("notice");
    (n.b("open") && at - n.i("at") >= far::GRACE) || (n.b("pending") && at - n.i("claimedAt") >= far::GRACE)
}
/// The words a task's event is told by: a risky task that waits for your yes, with its criteria, its proofs and the
/// command (risk_class.rs).
pub fn told_title(t: &Obj) -> String {
    let risk = if t.s("stage") == "approval" { crate::risk_class::words(t) } else { String::new() };
    if risk.is_empty() { t.t("title") } else { format!("{} ; {risk}", t.s("title")) }
}
/// The housekeeping pass: each event is noted on its task once (`notice`), and the command is run for it. While a board
/// of another machine listens, a new event is left open for it to tell (`open`), and told here once `far::GRACE` is past.
pub fn notify_pass(tasks: &[Obj]) {
    let how = setting_text("board.notify", None);
    let at = now();
    let listened = far::watched(at);
    for seen in tasks {
        if noted(seen, event_of(seen)) && !overdue(seen, at) { continue; }
        let mut fresh = false;
        let Ok(t) = update(seen.s("id"), |t| {
            let ev = event_of(t);
            if noted(t, ev) {
                if !overdue(t, at) { return Ok(Change::Keep); }
                let n = t.obj_mut("notice");
                for k in ["open", "pending", "claimedAt"] { n.del(k); }
                n.put("told", crate::util::hostname()); n.put("at", at);
                fresh = true;
                return Ok(Change::Write);
            }
            let open = listened && !ev.is_empty();
            t.put("notice", if ev.is_empty() { Value::Null } else if open { json!({ "event": ev, "stage": t.s("stage"), "at": at, "open": true }) } else { json!({ "event": ev, "stage": t.s("stage"), "at": at }) });
            fresh = !ev.is_empty() && !open;
            Ok(Change::Write)
        }) else { continue };
        if !fresh || how == "none" || how == "bell" { continue; }
        let env = [("HERDR_PROJECTS_ID", t.t("id")), ("HERDR_PROJECTS_TITLE", told_title(&t)), ("HERDR_PROJECTS_EVENT", t.at("notice").t("event"))];
        crate::runner::detached_sh(&how, &env);
    }
}
