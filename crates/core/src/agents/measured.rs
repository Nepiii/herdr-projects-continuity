//! The wait of a turn, measured: how long its Bash commands took, less the processor time their processes used. A
//! command that waits uses none, however its wait is written; a test or a build does. The hook (`wait-guard`,
//! wait_guard.rs) notes where a command starts (PreToolUse) and adds what it took when it ends (PostToolUse,
//! PostToolUseFailure), in `wait-measured.json` in the task's temporary folder, for each conversation's turn. Past
//! 13 and a half minutes of wait, or 30 minutes in all, the next command is refused with exit code 2; a way out of
//! the turn still runs (way_out.rs): the task's own report, `git add`, `git commit`, git's reads. Commands that run at one moment count once. The processor time is the one the kernel
//! adds to the agent's program as its children end, so a process that left its parent uses none here, and neither
//! does a wait for the network. A command sent to the background adds to the whole only; one with no end (stopped,
//! its program killed) adds nothing, and what cannot be read refuses nothing.
use super::way_out::is_way_out;
use super::waited::{open, save};
use super::spent::spent;
use crate::json::*;

/// The most wait in one turn, and the most time of its commands in all, in nanoseconds.
pub const MOST_WAIT: i64 = 810 * 1_000_000_000;
pub const MOST: i64 = 1800 * 1_000_000_000;
pub const REFUSED: &str = "plafond d'attente du tour atteint : termine ton tour et rapporte";

/// One moment: the time (nanoseconds the machine was awake, so a sleeping laptop waits nothing), and the agent's program
/// with the processor time of its ended children.
#[derive(Clone, Copy)]
pub struct Moment { pub at: i64, pub agent: Option<(i32, i64)> }
pub fn now() -> Moment { Moment { at: awake(), agent: agent() } }
pub fn awake() -> i64 {
    if let Some(ms) = crate::clock::fixed() { return ms * 1_000_000; }
    #[cfg(target_os = "macos")]
    let clock = libc::CLOCK_UPTIME_RAW;
    #[cfg(not(target_os = "macos"))]
    let clock = libc::CLOCK_MONOTONIC;
    let mut t: libc::timespec = unsafe { std::mem::zeroed() };
    unsafe { libc::clock_gettime(clock, &mut t) };
    // From a day before the machine started: what a file tells of is past, on a machine just started too.
    (t.tv_sec as i64 + 86_400) * 1_000_000_000 + t.tv_nsec as i64
}
/// The agent's program: the nearest process above this one that is not a shell.
fn agent() -> Option<(i32, i64)> {
    let mut pid = std::os::unix::process::parent_id() as i32;
    for _ in 0..6 {
        if pid <= 1 { return None; }
        let p = spent(pid)?;
        if !["sh", "bash", "zsh", "dash"].contains(&p.name.trim_start_matches('-')) { return Some((pid, p.children)); }
        pid = p.parent;
    }
    None
}
/// Why this command may not start; one that may is noted in `totals`.
pub fn start(totals: &mut Obj, input: &Value, m: Moment, board: &str) -> Option<&'static str> {
    let (session, turn, call) = (input.s("session_id"), input.s("prompt_id"), input.s("tool_use_id"));
    let cmd = input.at("tool_input").at("command").as_str()?;
    if session.is_empty() || turn.is_empty() { return None; }
    let mut t = totals.get(session).and_then(|v| v.as_object()).filter(|t| t.s("turn") == turn && sound(t, m.at)).cloned().unwrap_or_default();
    if (worth(&t, "waits") > MOST_WAIT || worth(&t, "spans") > MOST) && !(is_way_out(cmd, board) && input.at("tool_input").at("run_in_background").as_bool() != Some(true)) { return Some(REFUSED); }
    if call.is_empty() { return None; }
    t.put("turn", turn);
    let mut starts = t.get("starts").and_then(|v| v.as_object()).cloned().unwrap_or_default();
    starts.put(call, moment(m));
    t.put("starts", Value::Object(starts));
    for k in ["spans", "waits"] { if !t.has(k) { t.put(k, Vec::<Value>::new()); } }
    totals.put(session, Value::Object(t));
    None
}
/// Exact: a float does not hold the nanoseconds of a long uptime.
fn whole(v: &Value, k: &str) -> i64 { v.at(k).as_i64().unwrap_or(0) }
fn worth(t: &Obj, spans: &str) -> i64 { t.arr(spans).iter().map(|s| whole(s, "worth")).fold(0, i64::saturating_add) }
/// Is this a turn as it is kept here, at this moment? Anything else counts as no turn: it starts from nothing. The
/// spans follow one another and end by now; each is worth its length, a wait's at most that, inside a span.
fn sound(t: &Obj, now: i64) -> bool {
    let past = |v: &Value| v.as_i64().is_some_and(|n| (0..=now).contains(&n));
    let span = |s: &Value| past(s.at("from")) && past(s.at("to")) && whole(s, "from") <= whole(s, "to") && s.at("used").as_i64().is_some_and(|n| n >= 0) && s.at("worth").as_i64().is_some_and(|n| (0..=whole(s, "to") - whole(s, "from")).contains(&n));
    let row = |k: &str| t.at(k).as_array().is_some_and(|a| a.iter().all(span) && a.windows(2).all(|w| whole(&w[0], "to") <= whole(&w[1], "from")));
    let start = |b: &Value| past(b.at("at")) && ["pid", "used"].iter().all(|k| !b.has(k) || b.at(k).as_i64().is_some_and(|n| n >= 0));
    row("spans") && row("waits")
        && t.arr("spans").iter().all(|s| whole(s, "worth") == whole(s, "to") - whole(s, "from"))
        && t.arr("waits").iter().all(|w| t.arr("spans").iter().any(|s| whole(s, "from") <= whole(w, "from") && whole(w, "to") <= whole(s, "to")))
        && t.o("starts").is_some_and(|o| o.values().all(start))
}
/// A command ended: what it took is added, the time commands ran at one moment counted once.
pub fn end(totals: &mut Obj, input: &Value, m: Moment) {
    let session = input.s("session_id");
    let Some(mut t) = totals.get(session).and_then(|v| v.as_object()).filter(|t| t.s("turn") == input.s("prompt_id") && sound(t, m.at)).cloned() else { return };
    let Some(mut starts) = t.get("starts").and_then(|v| v.as_object()).cloned() else { return };
    let Some(began) = starts.remove(input.s("tool_use_id")).filter(|b| b.is_object()) else { return };
    t.put("starts", Value::Object(starts));
    // Claude Code's own duration of the command, when it gives one, starts later than the hook.
    let ran = input.get("duration_ms").and_then(|d| d.as_i64()).map(|ms| m.at.saturating_sub(ms.saturating_mul(1_000_000)));
    let from = whole(&began, "at").max(ran.unwrap_or(i64::MIN));
    if from <= m.at {
        add(&mut t, "spans", from, m.at, None);
        // One its timeout sent to the background still runs: the kernel has not added what it used.
        let left = !input.at("tool_response").s("backgroundTaskId").is_empty();
        if let Some((_, used)) = m.agent.filter(|a| !left && whole(&began, "pid") == a.0 as i64) { add(&mut t, "waits", from, m.at, Some((whole(&began, "used"), used))); }
    }
    totals.put(session, Value::Object(t));
}
/// Adds a span: it and the spans it meets become one, worth its length, less the processor time used since it began
/// (`used`: then and now).
fn add(t: &mut Obj, spans: &str, from: i64, to: i64, used: Option<(i64, i64)>) {
    let (mut a, mut before) = (from, used.map_or(0, |u| u.0));
    let mut kept = vec![];
    for s in t.arr(spans).iter().cloned() {
        if whole(&s, "to") <= from { kept.push(s); } else if whole(&s, "from") < a { a = whole(&s, "from"); before = whole(&s, "used"); }
    }
    let worth = (to - a - used.map_or(0, |u| (u.1 - before).max(0))).max(0);
    kept.push(json!({ "from": a, "to": to, "used": before, "worth": worth }));
    t.put(spans, kept);
}
fn moment(m: Moment) -> Value { json!({ "at": m.at, "pid": m.agent.map(|a| a.0), "used": m.agent.map(|a| a.1) }) }
/// The hook's part: the file of the task's folder around `start` and `end`. `board`: the board's program.
pub fn hook(input: &Value, board: &str) -> Option<&'static str> {
    if input.s("tool_name") != "Bash" { return None; }
    let (mut f, mut totals) = open("wait-measured.json")?;
    let why = match input.s("hook_event_name") {
        "PreToolUse" => start(&mut totals, input, now(), board),
        "PostToolUse" | "PostToolUseFailure" => { end(&mut totals, input, now()); None }
        _ => return None,
    };
    if why.is_none() { save(&mut f, totals); }
    why
}
