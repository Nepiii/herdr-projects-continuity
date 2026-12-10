//! The longest turn of a task's Codex agent: 30 minutes, the time the machine slept, a dialog waited or the agent was at
//! rest left out; a chat is yours and has none. Claude's
//! waits are measured by its hook (agents/measured.rs); Codex runs a hook only once a human approved it, so the board
//! measures the whole turn instead, from its saved conversation. Past the cap the turn is interrupted, and once it has
//! ended that way the agent is told what Claude's is. Run by the keeper's tick. A reviewer has `review.timeout`.
use crate::agents::adapter::find_session;
use crate::agents::codex_open::{standing, Standing};
use crate::agents::installed::{file_for, interrupt_key};
use crate::agents::measured::{MOST, REFUSED};
use crate::delegate::task_line;
use crate::flow::pane_owner::{agents_pane, coordinators_pane};
use crate::flow::{ready, send, task};
use crate::json::*;
use crate::runner::runner_alive;
use crate::store::repos::cwd_of;
use crate::store::tasks::{update_wait, Change};
use std::path::Path;

/// How often a turn is looked at, in nanoseconds.
const EVERY: i64 = 15 * 1_000_000_000;
/// A longer time without a look (no keeper ran) is not counted: nobody saw whether the agent worked.
const UNSEEN: i64 = 4 * EVERY;
/// How long after its interrupt a turn's end is still taken for that interrupt's: later, it is somebody else's doing.
const RECENT: i64 = 120 * 1_000_000_000;

/// `awake`: the nanoseconds this machine was awake (agents/measured.rs).
pub fn tick(rows: &[Obj], awake: i64) { for t in rows { look(t, awake); } }
/// The agent is at work for the board, and nothing else has the next move.
fn at_work(t: &Obj) -> bool {
    t.s("agent") == "codex" && task::is_agent_task(t) && t.s("stage") == "working" && !t.b("archivedAt") && !t.b("asleep")
        && !crate::chat_only::is_chat(t) && !t.at("chat").is_object() && !runner_alive(t) && !ready::pending(t) && !t.b("selfBlocked")
}
fn look(t: &Obj, awake: i64) {
    if !at_work(t) || t.at("live").at("status").as_str().is_none() { return; } // gone, another session's, herdr down
    let was = t.at("codexTurn").clone();
    let since = awake - was.i("at");
    let soon = was.is_object() && (0..EVERY).contains(&since);
    // herdr shows it at work, or cannot tell ("unknown", as Codex may be): at rest or at a dialog no time is the turn's.
    // A change between the two is taken at once, and the time since the look before
    // counts only when herdr told of none since (hook.rs): what is not known to be work is left out.
    let runs = ["working", "unknown"].contains(&t.at("live").s("status"));
    let turned = was.is_object() && was.b("paused") == runs;
    if soon && !turned && !was.b("over") { return; }
    let cwd = cwd_of(t);
    // A first turn's conversation may be named by nobody yet: herdr, or the agent's first turn end, names it.
    let found = if t.b("session") || t.b("transcript") { None } else { find_session("codex", &cwd, if t.b("startedAgentAt") { t.i("startedAgentAt") } else { t.i("armedAt") }, &task_line(t)) };
    let session = found.unwrap_or_else(|| t.t("session"));
    let Some(stands) = file_for("codex", t.so("transcript").map(Path::new), &session, &cwd).and_then(|f| standing(&f)) else {
        if !was.is_object() || was.s("turn").is_empty() { swap(t, &was, json!({ "turn": "", "used": 0, "at": awake })); } // not looked for again at once
        return;
    };
    let turn = match stands {
        Standing::Open(_) if soon && !turned => return,
        Standing::Open(id) => id,
        ended => {
            if !was.is_object() { return; }
            let told = ended == Standing::Interrupted && was.b("over") && (0..RECENT).contains(&since) && !t.b("sent") && agent_now(t).is_some();
            if swap(t, &was, Value::Null) && told && send::send_own(t.s("id"), REFUSED, "codexTurn", t.b("mergeIntent"), Obj::new(), 0).is_err() { swap(t, &Value::Null, was); }
            return;
        }
    };
    let same = was.is_object() && was.s("turn") == turn;
    // A machine started again counts from 0: what was used stays, this look adds nothing.
    let worked = runs && !was.b("paused") && was.at("pausedSeq") == t.at("pausedSeq") && (0..=UNSEEN).contains(&since);
    let used = if same { was.i("used") + if worked { since } else { 0 } } else { 0 };
    // herdr is asked first, then the task under its lock: nothing lies between the last look at it and the key.
    let over = used > MOST && runs && agent_now(t).is_some_and(|s| ["working", "unknown"].contains(&s.as_str()));
    if !swap(t, &was, json!({ "turn": turn, "used": used, "at": awake, "over": over, "paused": !runs, "pausedSeq": t.at("pausedSeq") })) { return; }
    if over { let _ = task::h(t).agent_keys(t.at("link").s("pane"), &[interrupt_key("codex")]); } // again at the next look, should it not have stopped
}
/// herdr's status of the task's agent at this moment; None: another terminal is in its pane, or herdr cannot say.
fn agent_now(t: &Obj) -> Option<String> {
    let (pane, a) = (t.at("link").s("pane"), task::h(t).agent_get(t.at("link").s("pane")).ok()??);
    let term = a.s("terminal_id");
    (agents_pane(t, term) && !coordinators_pane(t.at("link").s("socket"), pane, term)).then(|| a.t("agent_status"))
}
/// The mark of the turn changed, if the task still is as it was looked at.
fn swap(t: &Obj, was: &Value, new: Value) -> bool {
    let mut done = false;
    let _ = update_wait(t.s("id"), 300, |c| {
        if !at_work(c) || *c.at("codexTurn") != *was || ["link", "session", "transcript", "armedAt", "pausedSeq"].iter().any(|k| c.at(k) != t.at(k)) { return Ok(Change::Keep); }
        done = true;
        if new.is_null() { c.del("codexTurn"); } else { c.put("codexTurn", new.clone()); }
        Ok(Change::Write)
    });
    done
}
