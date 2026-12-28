//! Every task of its area, under your `approve.coordinator yes`: a coordinator on autopilot then looks after not only
//! its own tasks but every task of its area on this machine (yours, those another coordinator started outside
//! autopilot), so that one that fails, asks, is blocked, stops at a limit or waits for a merge's yes wakes it, and it
//! may act on it in its wake. A task a coordinator on autopilot holds as its own (added or started) stays that one's
//! while it is on; any other goes to the nearest on autopilot (its repo's, then the machine's, then the main
//! Coordinator), in whichever herdr session of this machine it runs (the task's own once its agent lives in one, and
//! never one whose board no longer looks), so it is retried once, not twice. Its retries of a task not its own are kept in its record
//! (`looked`), each with whether they are used up (`left`): that wakes it once more, `relances épuisées`, and then no
//! more. A retry forgets that the task was seen stuck, so failing again before the board looks still wakes it.
use super::care::{in_area, repo_of};
use super::record::{task_rec, with_task};
use crate::coordinator::state::dir_of;
use crate::store::files::read_obj;
use std::path::PathBuf;
use crate::coordinator::co::Co;
use crate::json::*;

/// What a wake says of a task whose retries are used up.
pub const SPENT: &str = "relances épuisées";
/// Is your `approve.coordinator yes` in force (whoever asks: the board's own look too).
pub fn on() -> bool { crate::store::settings::lookup::setting_text(crate::finish::coordinator_yes::SETTING, None) == "yes" }
/// Does it look after this task under `approve.coordinator yes`: in its area on this machine, and its own or no other
/// coordinator's on autopilot (of any herdr session of this machine that may act on it), and then it the nearest.
pub fn looks_after(co: &Co, t: &Obj) -> bool {
    if !on() || !in_area(co, t) || t.b("host") { return false; }
    let (me, near) = (dir_of(co), near(t));
    // On, and its board still looks: a closed session's record, left on, takes nothing (`lookedAt`, events.rs).
    let alive = |ap: &Obj| ap.b("on") && crate::clock::now() - ap.i("lookedAt") < STALE_MS;
    let on: Vec<&(PathBuf, Obj)> = near.iter().filter(|(_, ap)| alive(ap)).collect();
    let owner = on.iter().find(|(_, ap)| task_rec(ap, t.s("id")).is_some()).or(on.first());
    owner.map(|(d, _)| *d == me).unwrap_or(false)
}
/// How long after its board's last look a coordinator's autopilot no longer counts for another session's.
const STALE_MS: i64 = 5 * 60_000;
/// The coordinators of this machine whose area holds a task, the nearest first (its repo's, the machine's, the main
/// one; one session before another by its name), each its folder and its autopilot record. A task whose agent lives
/// in a herdr session is acted on from there only (flow/live.rs: assert_here): only that session's coordinators.
fn near(t: &Obj) -> Vec<(PathBuf, Obj)> {
    let top = dir_of(Co::top("")).parent().map(PathBuf::from).unwrap_or_default();
    let linked = t.at("link").s("socket");
    let mut sessions: Vec<PathBuf> = std::fs::read_dir(&top).map(|d| d.flatten().map(|e| e.path()).filter(|p| p.is_dir()).collect()).unwrap_or_default();
    if !linked.is_empty() { let name = crate::herdr::cli::session_name(linked); sessions.retain(|p| p.file_name().is_some_and(|n| *n == *name)); }
    sessions.sort();
    let repo = dir_of(Co::project("", &repo_of(t))).file_name().map(PathBuf::from).unwrap_or_default();
    [PathBuf::from("projects").join(repo), PathBuf::from("machine"), PathBuf::new()].iter()
        .flat_map(|sub| sessions.iter().map(move |s| s.join(sub)))
        .map(|d| { let ap = read_obj(&d.join("state.json")).and_then(|c| c.o("autopilot").cloned()).unwrap_or_default(); (d, ap) }).collect()
}
/// Blocked for something else than a question or a permission (an access, someone else; not a conversation at rest), or its reviewer needs you.
pub fn blocked(t: &Obj) -> bool { !t.b("archivedAt") && ((t.s("stage") == "asks" && !["question", "permission", crate::chat_rest::KIND].contains(&t.s("kind"))) || t.s("stage") == "reviewneeds") }
/// What a task of its area waits for, beyond what `need_of` says of its own: a merge's yes it may give (risky, or
/// under `autopilot.approve no`, too), one held (a failure, main it could not be brought up to date with), or
/// someone (blocked).
pub fn need(t: &Obj) -> Option<&'static str> {
    if t.b("archivedAt") { return None; }
    if t.s("stage") == "approval" { return Some(if t.b("failure") || t.b("syncBlocked") { "failed" } else { "yes" }); }
    blocked(t).then_some("blocked")
}
/// The retries it used on a task: of its own, or of one it looks after.
pub fn retries(ap: &Obj, id: &str) -> i64 { task_rec(ap, id).map(|r| r.i("retries")).unwrap_or_else(|| ap.at("looked").at(id).i("retries")) }
/// One more retry of a task. Under `approve.coordinator yes` it forgets that the task was seen stuck: failing again
/// before the board looks is a new need (events.rs).
pub fn count_retry(ap: &mut Obj, id: &str) {
    if on() { if let Some(seen) = ap.get_mut("seen").and_then(|s| s.get_mut(id)).and_then(|m| m.as_array_mut()) { seen.retain(|m| !m.as_str().unwrap_or("").starts_with("stuck")); } }
    super::stuck_once::forget(ap, id); // a retry: the same state after it is a new one
    if task_rec(ap, id).is_some() { return with_task(ap, id, |r| { let n = r.i("retries") + 1; r.put("retries", n); }); }
    let n = retries(ap, id) + 1;
    looked(ap, id, "retries", json!(n));
}
/// Is the task left to you: its retries used up (and said, for one not its own).
pub fn spent(ap: &Obj, id: &str) -> bool { task_rec(ap, id).map(|r| r.b("left")).unwrap_or_else(|| ap.at("looked").at(id).b("left")) }
pub fn mark_spent(ap: &mut Obj, id: &str) { if task_rec(ap, id).is_some() { with_task(ap, id, |r| { r.put("left", true); }); } else { looked(ap, id, "left", json!(true)); } }
fn looked(ap: &mut Obj, id: &str, k: &str, v: Value) {
    let mut all = ap.o("looked").cloned().unwrap_or_default();
    let mut one = all.o(id).cloned().unwrap_or_default();
    one.put(k, v);
    all.put(id, Value::Object(one));
    ap.put("looked", Value::Object(all));
}
