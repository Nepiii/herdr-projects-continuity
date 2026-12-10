//! Measure waits visible only in the live board, using the same state and kind as its row.
use crate::clock::now;
use crate::herdr::cli::same_socket;
use crate::json::*;
use crate::store::{inbox::pending_text, measures::requests, tasks::{update_wait, Change, Task}};

fn tracks(t: &Obj) -> bool { ["working", "attempts"].contains(&t.s("stage")) && !t.b("attemptOf") && !t.b("archivedAt") }
fn observe(t: &mut Task, live: &Value) -> bool {
    let before = t.insert("pendingText".into(), json!(!pending_text(t.s("id")).is_empty()));
    let silent = t.shift_remove("silentCo"); // the saved coordinator flag is measured by the task store
    let sh = crate::state::show(t, live, now());
    if let Some(v) = silent { t.put("silentCo", v); }
    if let Some(v) = before { t.put("pendingText", v); } else { t.del("pendingText"); }
    let wait = ["blocked", "error"].contains(&sh.state) && sh.kind.as_deref() != Some("other") && sh.usage.is_none();
    let kind = sh.kind.as_deref().unwrap_or(if sh.state == "error" { "error" } else { "question" });
    requests::live(t, wait.then_some((kind, sh.msg.as_str())))
}

/// A dialog can open and close between two keeper ticks. The hook already validated the pane and the reading.
pub fn pane(t: &mut Task, status: &str, before: &Value) {
    if tracks(t) && (status == "blocked" || before.s("status") == "blocked") {
        observe(t, &json!({ "status": status }));
    }
}

/// Time-based waits and attempts are derived by the keeper; the saved task can have moved since the board read it.
pub fn pass(socket: &str, rows: &[Obj]) {
    // A flag saved by an earlier version already puts even an unassigned task under Needs you.
    for row in rows.iter().filter(|t| crate::silent::flagged(t) && crate::shown::states::needs_you(t) && !t.at("measured").b("request")) {
        let _ = update_wait(row.s("id"), 0, |t| Ok(
            if crate::silent::flagged(t) && crate::store::retries::waiting_of(t).is_none() && !t.b("dropped") && !t.at("measured").b("request") { Change::Write } else { Change::Keep }
        ));
    }
    for row in rows.iter().filter(|t| tracks(t) && same_socket(t.at("link").s("socket"), socket) && !t.at("live").b("down") && !t.at("live").b("away")) {
        if !crate::shown::states::needs_you(row) && !row.at("measured").b("liveRequest") { continue; }
        let _ = update_wait(row.s("id"), 0, |t| {
            if !tracks(t) || ["stage", "at", "armedAt", "link", "last", "etaWake", "ready", "measured"].iter().any(|key| t.at(key) != row.at(key)) { return Ok(Change::Keep); }
            if row.s("stage") == "attempts" {
                let wait = crate::shown::states::needs_you(row);
                let k = if row.b("kind") { row.s("kind") } else { "question" };
                return Ok(if requests::live(t, wait.then_some((k, row.s("note")))) { Change::Write } else { Change::Keep });
            }
            Ok(if observe(t, row.at("live")) { Change::Write } else { Change::Keep })
        });
    }
}
