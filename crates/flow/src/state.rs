//! (herdr status, stage) -> what the board shows. The one mapping function. The board draws five states: idle,
//! working, blocked, done, error; blocked carries a kind. herdr has no `error` state and no blocked `kind` today:
//! when it exposes them (OSC 7501), this is the only place to change.
use crate::attempts::words::{attempts_shown, pick_line};
use crate::check_progress::check_shown;
use crate::json::*;
use crate::limits::shown::limits_of;
use crate::status_kept::{quiet_line, quiet_plain};
use crate::store::files::RUNNER_STAGES;
use crate::store::retries::{wait_line, waiting_of};

pub const STATES: [&str; 5] = ["idle", "working", "blocked", "done", "error"];
/// The row of a task whose agent is at rest with its `ready` report, before the finish line takes it.
pub const FINISHING: &str = "Finishing";
/// The row of a task whose agent stopped with no report: nothing starts until it reports, or you finish it.
pub const NO_REPORT: &str = "At rest, no report";
fn stage_line(stage: &str) -> &'static str {
    match stage { "starting" => "Starting", "queued" => "Waiting for a free slot", "setup" => "Setting up", "checking" => "Running the check", "pushing" => "Pushing the branch", "reviewing" => "Under review", "merging" => "Merging", _ => "" }
}
/// What the board shows of a task: its state and the words of its row.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Show {
    pub state: &'static str, pub kind: Option<String>, pub msg: String, pub app: String, pub progress: Option<f64>, pub eta: Option<i64>,
    pub plain: bool, pub review: bool, pub stale: bool, pub exited: bool, pub reviewing: bool, pub plan: bool, pub limits: Option<Value>,
    /// At rest ("Finishing", or "At rest, no report") for longer than `board.stuckAfter`: it needs you, and the finish
    /// key takes it on.
    pub stuck: bool,
    /// Stopped by its provider's usage limit (limits/usage.rs): the stop, with `auto` when this machine carries it on
    /// by itself once the limit has reset. Its row waits apart from "needs you".
    pub usage: Option<Value>,
    /// Its agent's terminal is gone: the retry key starts its agent again, the yes key finishes it as it is.
    pub gone: bool,
}
/// Whom the Watcher follows in a stage: the reviewer under review, the agent at work.
pub fn role_of(t: &Obj) -> &'static str { match t.s("stage") { "reviewing" => "reviewer", "working" => "agent", _ => "" } }
/// When that assignment began: this review round, or the agent's work since you last set it going.
pub fn began(t: &Obj, role: &str) -> i64 { match role { "reviewer" => t.i("reviewAt"), "agent" => t.i("since").max(t.i("workAt")), _ => 0 } }
/// Under 5% the minutes left would be a huge number that means nothing, so there are none.
pub const MIN_PERCENT: f64 = 5.0;
/// Minutes left, from the percent and the time spent so far: elapsed × (100 − percent) ÷ percent.
pub fn eta_of(percent: &Value, from: i64, now: i64) -> Option<i64> {
    let p = number(percent);
    if !percent.is_number() || p < MIN_PERCENT || from == 0 { return None; }
    if p >= 100.0 { return Some(0); }
    Some((((now - from).max(0) as f64 / 60000.0) * (100.0 - p) / p).round().clamp(1.0, 99999.0) as i64)
}
/// With no live reading, show what was last seen rather than guessing.
fn last_known(t: &Obj) -> &'static str { if t.at("last").s("status") == "blocked" { "blocked" } else { "working" } }
/// Has the agent worked on what it was last asked? herdr saw it work since the turn was armed, or a turn herdr counts
/// as finished, and the finish line has not handled, ended after the turn was armed.
fn worked(t: &Obj, live: &Value) -> bool {
    if t.b("pendingText") { return false; }
    let armed = t.i("armedAt");
    let comp = live.at("agent").at("completion_seq");
    if t.i("workedAt") >= armed.max(1) { return true; }
    if t.i("restAt") >= armed.max(1) { return true; } // a stop of this turn was handled: it stopped with no report
    !comp.is_null() && comp != t.at("handled").at("comp") && t.at("last").at("comp") == comp && turn_end(t) > armed
}
/// When herdr counted the agent's last turn as finished: when that count was first seen, else its reading.
fn turn_end(t: &Obj) -> i64 { if t.at("last").has("compAt") { t.at("last").i("compAt") } else { t.at("last").i("at") } }
/// Since when its agent is at rest: from when herdr first saw it in the state it is in now, never from an older count of
/// finished turns.
pub fn rest_since(t: &Obj) -> i64 { let l = t.at("last"); (if l.has("seqAt") { l.i("seqAt") } else { l.i("at") }).max(t.i("workedAt")).max(t.i("restAt")) }
/// How long a task's agent has been at rest after its work, when that is longer than `board.stuckAfter` (`none`: never).
pub fn stuck_for(t: &Obj, now: i64) -> Option<i64> {
    let after = crate::store::settings::values::ms(crate::store::settings::lookup::setting("board.stuckAfter", None).as_str().unwrap_or(""));
    let since = rest_since(t);
    (after > 0 && since > 0 && now - since > after).then(|| now - since)
}
/// At rest after its work. Its `ready` report taken soon: "Finishing". No report: nothing starts (flow/ready.rs); a turn
/// that ended on a question needs you at once. Past `board.stuckAfter`: stuck, and it needs you.
fn at_rest(t: &Obj, now: i64, out: &dyn Fn(&'static str, &dyn Fn(&mut Show)) -> Show) -> Show {
    if t.b("etaWake") { return out("working", &|_| {}); }
    let w = if crate::flow::ready::pending(t) { FINISHING } else { NO_REPORT };
    // Its turn ended on a question, with no report: it waits for your answer (its last line is the question). As a stop
    // past `board.stuckAfter`, the yes key still finishes it as it is.
    if w == NO_REPORT && crate::chat_rest::asks_in_words(t.s("said")) {
        let q = crate::store::tasks::one_line(t.s("said").trim().lines().last().unwrap_or(""), 2048);
        return out("blocked", &|s| { s.kind = Some("question".into()); s.msg = q.clone(); s.stuck = true; });
    }
    match stuck_for(t, now) {
        Some(age) => out("blocked", &|s| { s.msg = format!("{w} · stuck for {}", crate::shown::words::age(age)); s.stuck = true; }),
        None => out("working", &|s| s.msg = w.into()),
    }
}
/// `live` describes the task's worker pane right now: { status } (herdr's agent status), { status: null } (no agent
/// in it), { gone }, { away: session }, { down }, or null (not looked up: a task with no agent).
pub fn show(t: &Obj, live: &Value, now: i64) -> Show {
    // A guess left over from the other role is not shown as this one's.
    let role = role_of(t);
    let watch = if !role.is_empty() && t.at("watch").b("role") && t.at("watch").s("role") != role { &NULL } else { t.at("watch") };
    let eta = if !role.is_empty() && watch.s("role") == role { eta_of(watch.at("progress"), began(t, role), now) } else { None };
    let limits = limits_of(t, now);
    let base = Show { state: "", app: if t.b("app") { t.t("app") } else { String::new() }, msg: t.t("msg"), limits: limits.clone(), ..Default::default() };
    let out = |state: &'static str, f: &dyn Fn(&mut Show)| { let mut s = base.clone(); s.state = state; f(&mut s); s };
    let pct = |w: &Value| w.at("progress").is_number().then(|| w.f("progress"));
    let agent = t.b("app") && t.s("app") != t.s("owner");
    // A turn cut off by a passing provider error, and the board waiting to try again by itself: work going on.
    if let Some(w) = waiting_of(t) { let msg = wait_line(w, now); let rv = w.s("who") == "reviewer"; return out("working", &|s| { s.msg = msg.clone(); s.reviewing = rv; }); }
    // Its coordinator took no turn on what it was told of it (silent.rs): yours, with the reason, wherever it stands.
    if let Some((kind, msg)) = crate::store::tasks::silent_coordinator_wait(t) {
        return out("blocked", &|s| { s.kind = Some(kind.into()); s.msg = msg.clone(); });
    }
    match t.s("stage") {
        // nobody started it; what it is to wait for (after.rs) is not said on its row: only once it is queued
        "todo" => return out("idle", &|_| {}),
        // delegated, and queued after other tasks (after.rs): its line says after which, or why it waits for you
        // One it waits for failed or stopped: it waits on that task, with whoever waits on others (after.rs: `afterHeld`).
        "after" => return if t.b("archivedAt") { out("idle", &|_| {}) } else if t.b("afterBlocked") { out("blocked", &|s| s.kind = Some("question".into())) } else if t.b("afterHeld") { out("blocked", &|s| s.kind = Some("other".into())) } else { out("working", &|_| {}) },
        // your own task: the progress and the minutes left you reported
        "progress" => return out("working", &|s| { s.app = t.t("owner"); s.progress = pct(t.at("watch")); s.eta = t.at("watch").at("eta").is_number().then(|| t.at("watch").i("eta")); }),
        "done" => return out("done", &|_| {}),
        // merged, its after-merge step not through yet (land/then.rs): not done, so nothing queued after it starts
        crate::land::then::STAGE => return out("working", &|s| if s.msg.is_empty() { s.msg = "After-merge step".into(); }),
        "failed" if crate::limits::usage::of(t).is_some() => { let u = crate::limits::usage::of(t).unwrap(); let mut j = u.json(); j["auto"] = json!(crate::limits::usage_tick::goes_on(&u, now)); return out("error", &|s| s.usage = Some(j.clone())); }
        "failed" => return if t.at("failure").b("auth") { out("blocked", &|s| s.kind = Some("auth".into())) } else { out("error", &|_| {}) },
        "approval" => return out("blocked", &|s| { s.kind = Some("permission".into()); s.review = !t.b("mergeFailed") && !t.b("syncBlocked"); }),
        "asks" if crate::chat_rest::at_rest(t) => return out("idle", &|s| s.kind = Some(crate::chat_rest::KIND.into())),
        "asks" if crate::chat_rest::dialog(t) => return out("blocked", &|s| { s.kind = Some("question".into()); s.msg = crate::chat_rest::DIALOG.into(); }),
        "asks" => return out("blocked", &|s| s.kind = Some(if t.b("kind") { t.t("kind") } else { "question".into() })),
        "plan" => return out("blocked", &|s| { s.kind = Some("permission".into()); s.plan = true; }),
        "nosummary" => return out("error", &|s| if s.msg.is_empty() { s.msg = "Stopped without a summary".into(); }),
        "reviewneeds" => return out("blocked", &|s| if s.msg.is_empty() { s.msg = "The reviewer needs you".into(); }),
        "stopped" => return if t.b("limitStop") { out("blocked", &|s| if s.msg.is_empty() { s.msg = "Stopped at a limit".into(); }) } else { out("idle", &|s| s.msg = "Stopped".into()) },
        "attempts" => {
            let kids: Vec<Obj> = t.arr("tries").iter().filter_map(|c| c.as_object().cloned()).collect();
            let a = attempts_shown(&kids, now);
            let st = a.state;
            return out(st, &|s| { s.kind = a.kind.map(String::from); s.msg = a.msg.clone(); s.progress = a.progress.map(|p| p as f64); s.eta = a.eta; });
        }
        "pick" => { let kids: Vec<Obj> = t.arr("tries").iter().filter_map(|c| c.as_object().cloned()).collect(); let line = pick_line(t, Some(&kids)); return out("blocked", &|s| { s.kind = Some("permission".into()); s.msg = line.clone(); }); }
        "tried" => return out("done", &|s| if s.msg.is_empty() { s.msg = "Passed".into(); }),
        "queued" | "starting" => { let line = stage_line(t.s("stage")); return out("working", &|s| if s.msg.is_empty() { s.msg = line.into(); }); }
        _ => {}
    }
    // Under review the Watcher follows the reviewer. No line of this round's yet: "Review just started".
    let own_line = t.b("msg") && ![stage_line("reviewing"), "under review"].contains(&t.s("msg")) && !t.b("comparing");
    if t.s("stage") == "reviewing" && t.b("comparing") {
        let msg = if watch.b("msg") { watch.t("msg") } else { "The reviewer compares the attempts".into() };
        return out("working", &|s| { s.msg = msg.clone(); s.progress = Some(pct(watch).unwrap_or(0.0)); s.eta = eta; s.reviewing = true; });
    }
    if t.s("stage") == "reviewing" {
        let msg = if watch.b("msg") { watch.t("msg") } else if own_line { t.t("msg") } else { quiet_line(t, "reviewer", t.i("reviewAt"), now) };
        let plain = !watch.b("msg") && !own_line && quiet_plain(t, "reviewer");
        return out("working", &|s| { s.msg = msg.clone(); s.plain = plain; s.progress = Some(pct(watch).unwrap_or(0.0)); s.eta = eta; s.reviewing = true; });
    }
    // The board's own check: the count its command reports and the minutes left, never the Watcher's guess.
    if t.s("stage") == "checking" && t.b("check") { let c = check_shown(t.at("check"), now); return out("working", &|s| { s.msg = c.msg.clone(); s.progress = c.progress.map(|p| p as f64); s.eta = c.eta; }); }
    if RUNNER_STAGES.contains(&t.s("stage")) { let line = stage_line(t.s("stage")); let p = pct(t.at("watch")); return out("working", &|s| { if s.msg.is_empty() { s.msg = line.into(); } s.progress = p; s.eta = eta; }); }
    if crate::silent::agent::gave_up(t) && !["working", "blocked"].contains(&live.s("status")) && !live.b("away") && !live.b("down") { return out("blocked", &|s| { s.msg = crate::silent::REASON.into(); s.stuck = true; }); }
    // A chat changed the code, and the board waits for you to be done before it reviews it (flow/chat.rs).
    if crate::flow::chat::held(t) && live.at("status").as_str().map(|s| s == "idle" || s == "done").unwrap_or(live.is_null()) { return out("working", &|s| s.msg = crate::flow::chat::HELD.into()); }
    // stage "working": the agent's own turn. herdr decides.
    if !agent || live.is_null() { let p = pct(watch); return out("working", &|s| { s.progress = p; s.eta = eta; }); }
    if live.b("down") { return out(last_known(t), &|s| { s.msg = "The herdr server is not running".into(); s.stale = true; }); }
    if live.b("away") { let away = live.t("away"); return out(last_known(t), &|s| { s.msg = format!("In session {away}"); s.stale = true; }); }
    if t.b("etaWake") && (live.b("gone") || live.at("status").is_null()) { return out("working", &|_| {}); }
    if live.b("gone") { return out("error", &|s| { s.msg = "The agent's terminal is gone".into(); s.gone = true; }); }
    let status = live.at("status");
    if status.is_null() { return out("error", &|s| { s.msg = "The agent has exited".into(); s.exited = true; }); }
    let stalled = crate::no_progress::stalled_for(t, now);
    match status.as_str().unwrap_or("") {
        "blocked" => { let pt = t.b("pendingText"); out("blocked", &|s| { s.kind = pt.then(|| "permission".into()); s.msg = if pt { "Queued: open the agent and answer its dialog first".into() } else { "Needs you".into() }; s.plain = !pt; }) }
        // At work for herdr, and nothing changed for `board.noProgressAfter`: it needs you; its agent goes on (no_progress.rs).
        "working" if stalled.is_some() => { let msg = crate::no_progress::words(stalled.unwrap_or(0)); out("blocked", &|s| s.msg = msg.clone()) }
        "working" => {
            let msg = if watch.b("msg") { watch.t("msg") } else if t.b("msg") { t.t("msg") } else { quiet_line(t, "agent", began(t, "agent"), now) };
            let plain = !watch.b("msg") && !t.b("msg") && quiet_plain(t, "agent");
            out("working", &|s| { s.msg = msg.clone(); s.plain = plain; s.progress = Some(pct(watch).unwrap_or(0.0)); s.eta = eta; })
        }
        // herdr cannot tell (Codex): its own turn-end report said it stopped, with no report of its work, or with one.
        "unknown" if t.i("restAt") >= t.i("armedAt").max(1) || crate::flow::ready::pending(t) => at_rest(t, now, &out),
        "unknown" => out("working", &|s| s.msg = "Cannot tell from herdr if it stopped".into()),
        // Idle or done. Text typed in a while ago that it has still not started on: say that.
        _ if t.at("sent").b("tries") => out("working", &|s| s.msg = "Has not started yet: pressing enter again".into()),
        _ if worked(t, live) => at_rest(t, now, &out),
        _ => { let w = if t.i("workedAt") >= t.i("startedAgentAt").max(1) { "About to continue" } else { "Starting" }; out("working", &|s| s.msg = w.into()) }
    }
}
