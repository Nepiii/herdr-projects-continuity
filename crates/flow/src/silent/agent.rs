//! A task's agent that is silent: the task is at work for the board, and its agent has been at rest with no report, or
//! gone, for `board.silentAfter`; or what was typed in was never taken ("Not started", submit.rs). Told again in its conversation as the board's own turn; its program is started first
//! when it is not there. The count (`silent` on the task) is of one wait: a report, words sent to the agent by anyone, or
//! a turn typed in its terminal begin another.
use crate::agents::helpers;
use crate::clock::now as clock;
use crate::flow::{ready, send};
use crate::json::*;
use crate::runner::runner_alive;
use crate::store::inbox::{pending_text, queue_text};
use crate::store::tasks::{change_with, get, one_line, update_wait, Change, Task};
use std::path::Path;

const WORDS: &str = "Board: no turn from you";
/// What the wait is about: the agent's last report and what was last sent to it, the board's own reminders left out.
fn wait_of(t: &Obj) -> (String, String) {
    let last = crate::store::said_by::last_typed(t.s("id"), WORDS);
    let (at, head) = last.unwrap_or_default();
    (format!("{}|{at}", t.i("reportSeq")), head)
}
/// The task's agent owes the board a turn or a report: at work, and nothing else has the next move.
fn owes(t: &Obj) -> bool {
    crate::flow::task::is_agent_task(t) && (t.s("stage") == "working" || crate::submit::not_started(t)) && !t.b("archivedAt") && !t.b("host") && !t.b("asleep")
        && !crate::chat_only::is_chat(t) && !t.at("chat").is_object() && crate::store::retries::waiting_of(t).is_none()
        && !runner_alive(t) && !ready::pending(t) && !t.b("selfBlocked") && !t.b("pendingText") && !t.b("etaWake")
}
/// Since when it has taken no turn, as herdr shows it now; None: in a turn, or herdr cannot say.
fn still_since(t: &Obj) -> Option<i64> {
    let live = t.at("live");
    let last = t.at("last");
    let seen = match live.at("status").as_str() {
        Some("idle" | "done") => if last.has("seqAt") { last.i("seqAt") } else { last.i("at") },
        Some("unknown") if t.i("restAt") >= t.i("armedAt").max(1) => 0, // Codex: its own turn-end report says it stopped
        Some(_) => return None,
        None if live.b("gone") || (live.is_object() && live.has("pane")) => t.i("exitedAt"),
        None => return None, // another session's, herdr down, not looked up
    };
    Some([seen, t.i("workedAt"), t.i("restAt"), t.i("armedAt"), t.i("startedAgentAt"), t.at("silent").i("at")].into_iter().max().unwrap_or(0))
}
pub fn look(t: &Obj, rows: &[Obj], now: i64, after: i64) {
    // A turn typed in its terminal: what waits after it is another wait.
    if t.b("silent") && t.s("turnBy") == "typed" && t.b("turnOpen") { let _ = update_wait(t.s("id"), 300, |t| { t.del("silent"); Ok(Change::Write) }); return; }
    if gave_up(t) {
        // It works after all: no longer silent.
        if t.at("live").s("status") == "working" { let _ = update_wait(t.s("id"), 300, |t| { t.del("silent"); Ok(Change::Write) }); }
        return;
    }
    // Its turn ended on a question (state.rs: at_rest): it waits for the human, who is told instead (escalate.rs).
    if !owes(t) || super::at_limit(rows, t.s("agent"), now) || crate::escalate::waits_for_you(t, now) { return; }
    let Some(since) = still_since(t) else { return };
    if since <= 0 || now - since < after { return; }
    let id = t.s("id");
    // A helper of its own still at work: it answers when that comes back.
    if t.so("transcript").map(|f| helpers::running(t.s("agent"), Path::new(f), t.i("startedAgentAt")) > 0).unwrap_or(false) { return; }
    let gone = t.at("live").at("status").is_null();
    if !gone && !pending_text(id).is_empty() { return; } // its next idle takes that in (hook.rs)
    let Some(cur) = get(id).filter(|c| owes(c) && c.at("armedAt") == t.at("armedAt") && c.i("workedAt") == t.i("workedAt")) else { return };
    let (wait, sent) = wait_of(&cur);
    let n = if cur.at("silent").s("wait") == wait { cur.at("silent").i("n") } else { 0 };
    if n >= super::MOST { needs_you(id, &cur); return; }
    let mark = json!({ "wait": wait, "n": n + 1, "at": now });
    let words = words(&cur, &sent, after);
    let done = if gone { start(id, &cur, &words, &mark) } else {
        let wake = cur.at("expectedWake");
        let reason = if wake.b("reason") { wake.t("reason") } else { "silent".into() };
        send::send_own(id, &words, &reason, wake.b("keepIntent") || cur.b("mergeIntent"), obj(json!({ "silent": mark, "failure": null })), wake.i("tries")).is_ok()
    };
    // herdr refused it: not counted, and not again for a minute.
    if !done { let _ = update_wait(id, 10000, |t| { t.put("silent", json!({ "wait": wait, "n": n, "at": now - after + 60_000 })); Ok(Change::Write) }); }
}
fn words(t: &Task, sent: &str, after: i64) -> String {
    let rest = t.i("restAt") >= t.i("armedAt").max(1);
    let what = if rest { "you stopped with no report, so nothing follows: carry on, or report where your work stands" } else { "what was sent to you still waits for your turn" };
    let last = if sent.is_empty() { String::new() } else { format!("\nLast sent to you: \"{}\"", one_line(sent, 160)) };
    format!("{WORDS} for {}: {what}.{last}", crate::shown::words::age(after))
}
/// Its program is not there: started again in the same conversation, with the words waiting for it.
fn start(id: &str, cur: &Task, words: &str, mark: &Value) -> bool {
    let waits = !pending_text(id).is_empty(); // what waited for it goes in with the start
    let ok = change_with(id, 10000, false, |t| {
        ready::cancel(t);
        for k in ["failure", "expectedWake", "watch"] { t.put(k, Value::Null); }
        t.put("stage", "working"); t.put("msg", ""); t.put("armedAt", clock()); t.put("turnOpen", true); t.put("turnBy", "reply"); t.put("silent", mark.clone());
        Ok(Change::Write)
    }, || if waits { Ok(()) } else { queue_text(id, &send::with_tail(cur, words), Obj::new()) }).is_ok();
    if ok { crate::runner::spawn_runner("restart", id, &[]); }
    ok
}
/// Told again twice, and nothing: it needs you. Its stage stays, as for one that is stuck: the finish key, `finish` and
/// your words take it on from there.
fn needs_you(id: &str, seen: &Task) {
    let _ = update_wait(id, 10000, |t| {
        if !owes(t) || t.at("armedAt") != seen.at("armedAt") || t.at("silent") != seen.at("silent") { return Ok(Change::Keep); }
        for k in ["expectedWake", "failure", "unsent", "sent"] { t.put(k, Value::Null); }
        t.put("stage", "working");
        let armed = t.at("armedAt").clone();
        t.obj_mut("silent").put("gaveUp", armed);
        Ok(Change::Write)
    });
}
/// It took no turn on its reminders, and nothing was sent to it since: it needs you.
pub fn gave_up(t: &Obj) -> bool {
    let g = t.at("silent").at("gaveUp");
    !g.is_null() && g == t.at("armedAt") && t.s("stage") == "working" && !t.b("archivedAt") && !ready::pending(t)
}
