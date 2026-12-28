//! Telling you that a task needs you, is ready to approve, or failed: the `board.notify` setting. `bell` rings the
//! terminal bell where a board is open; a command is run once per event, with the task's id, its title and what
//! happened in its environment; `none` does neither. A board also tells the tasks of the other machines it reads
//! (notify/far.rs).
pub mod far;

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
    // Its agent waits for someone else (a client, a colleague), or its conversation rests: nothing for you to hear about.
    let quiet = |t: &Obj| t.s("kind") == "other" || crate::chat_rest::at_rest(t);
    if st == "asks" && quiet(t) { return ""; }
    // Stopped by its provider's usage limit: said once for all of them on top of the board, never one by one; nor one
    // that waits on another task that stopped (after.rs: `afterHeld`).
    if crate::limits::usage::of(t).is_some() { return ""; }
    if crate::finish::review_limit::stopped(t) { return "needs you"; }
    if ["asks", "reviewneeds", "plan", "pick"].contains(&st) || (st == "stopped" && t.b("limitStop")) || (st == "after" && t.b("afterBlocked")) { return "needs you"; }
    if st == "attempts" { return if attempts_of(t).iter().any(|c| ["asks", "reviewneeds"].contains(&c.s("stage")) && !quiet(c)) { "needs you" } else { "" }; }
    if st == "failed" || st == "nosummary" { return "failed"; }
    if crate::silent::agent::gave_up(t) { return "needs you"; }
    if st == "approval" { return if t.b("failure") || t.b("prFailure") || t.b("syncBlocked") { "needs you" } else { "ready to approve" }; }
    ""
}
fn noted(t: &Obj, event: &str) -> bool { t.at("notice").s("event") == event && (event.is_empty() || t.at("notice").s("stage") == t.s("stage")) }
/// The housekeeping pass: each event is noted on its task once (`notice`), and the command is run for it.
pub fn notify_pass(tasks: &[Obj]) {
    let how = setting_text("board.notify", None);
    for seen in tasks {
        if noted(seen, event_of(seen)) { continue; }
        let mut fresh = false;
        let Ok(t) = update(seen.s("id"), |t| {
            let ev = event_of(t);
            if noted(t, ev) { return Ok(Change::Keep); }
            t.put("notice", if ev.is_empty() { Value::Null } else { json!({ "event": ev, "stage": t.s("stage"), "at": now() }) });
            fresh = !ev.is_empty();
            Ok(Change::Write)
        }) else { continue };
        if !fresh || how == "none" || how == "bell" { continue; }
        // A risky task that waits for your yes is told with its criteria, its proofs and the command (risk_class.rs).
        let risk = if t.s("stage") == "approval" { crate::risk_class::words(&t) } else { String::new() };
        let title = if risk.is_empty() { t.t("title") } else { format!("{} ; {risk}", t.s("title")) };
        let env = [("HERDR_PROJECTS_ID", t.t("id")), ("HERDR_PROJECTS_TITLE", title), ("HERDR_PROJECTS_EVENT", t.at("notice").t("event"))];
        crate::runner::detached_sh(&how, &env);
    }
}
