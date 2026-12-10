//! The measures: one JSON line for each task that ends or stops, and one for each
//! weekly quota reached, request for the human or release installed or not, appended to `measures.jsonl` (docs/measures.md). Written by the one change
//! that makes it so (tasks.rs), never by an agent. A line that cannot be written stops nothing.
pub mod requests;
pub mod journal;
use super::files::{data_dir, read_text, with_lock};
use crate::clock::{iso, now};
use crate::json::*;
use std::path::PathBuf;

/// The motifs whose stops are counted (sw-flow: finish/review_limit.rs, limits/budget.rs).
const STOPS: [&str; 2] = ["limite-budget", "limite-revue"];
pub fn file() -> PathBuf { data_dir().join("measures.jsonl") }
fn write(event: &str, what: Value) {
    let mut line = obj(json!({ "at": iso(now()), "event": event }));
    line.extend(obj(what));
    let _ = journal::append(&Value::Object(line));
}
fn add(tally: &mut Obj, why: &[Value]) { for w in why { let w = text(w); let n = tally.i(&w); tally.put(&w, n + 1); } }
fn newly(was: &Obj, t: &Obj, motif: &str) -> bool { t.at("blocked").s("motif") == motif && was.at("blocked").s("motif") != motif }
/// A change is about to be written: what is counted over the whole task (`measured`) goes with it. The rounds a restart
/// puts back to none are kept, but not the one of a fallback that could not start, which is taken back with its hand-over.
pub fn count(was: &Obj, t: &mut Obj) {
    let (before, undone) = (was.at("autoRounds"), t.arr("handovers").len() < was.arr("handovers").len());
    if t.at("autoRounds").is_null() && !undone && !before.arr("why").is_empty() {
        let mut r = t.at("measured").o("rounds").cloned().unwrap_or_default();
        add(&mut r, before.arr("why"));
        t.obj_mut("measured").put("rounds", r);
    }
    for m in STOPS {
        if !newly(was, t, m) { continue; }
        let mut s = t.at("measured").o("stops").cloned().unwrap_or_default();
        add(&mut s, &[json!(m)]);
        t.obj_mut("measured").put("stops", s);
    }
}
/// A change was written: the lines it makes.
pub fn note(was: &Obj, t: &Obj) {
    for m in STOPS.iter().filter(|m| newly(was, t, m)) { task(m, t); }
    if stopped(t) && !stopped(was) && !newly(was, t, "limite-budget") { ends("stopped", t); }
    let merged = t.b("mergedAt") && t.at("mergedAt") != was.at("mergedAt");
    if merged || (over(t) && !over(was)) {
        ends(if t.s("stage") != "done" { "archived" } else if merged { "merged" } else if t.b("dropped") { "dropped" } else { "done" }, t);
    }
}
/// A task is cleared away: abandoned, where it had not ended.
pub fn cleared(t: &Obj) {
    if !over(t) { ends("cleared", t); }
}
/// Stopped, and not by a limit still to be marked on it (`limiting`: actions/talk.rs, limits/reached.rs).
fn stopped(t: &Obj) -> bool { t.s("stage") == "stopped" && !t.b("limiting") }
fn over(t: &Obj) -> bool { t.s("stage") == "done" || t.b("archivedAt") }
/// One attempt of several is no task: its end is none.
fn ends(event: &str, t: &Obj) { if !t.b("attemptOf") { task(event, t); } }
fn task(event: &str, t: &Obj) {
    let now = t.at("autoRounds");
    let rounds = if now.is_null() || now.at("why").is_array() {
        let mut r = t.at("measured").o("rounds").cloned().unwrap_or_default();
        add(&mut r, now.arr("why"));
        Value::Object(r)
    } else { Value::Null };
    // Not counted, or not all of it (no limit is set): not known, and not 0.
    let spent = if t.at("spent").arr("owed").is_empty() { t.at("spent").at("total").clone() } else { Value::Null };
    let stops: Obj = STOPS.iter().map(|m| (m.to_string(), json!(t.at("measured").at("stops").i(m)))).collect();
    write(event, json!({ "task": t.at("id"), "repo": t.at("repo"), "spent": spent, "rounds": rounds, "stops": stops }));
}
/// A weekly quota is reached, first seen by this task: one line for each reset, or
/// for each cut-off where its message says none the board can read (sw-flow: limits/quota_told.rs).
pub fn quota(provider: &str, reset: Option<i64>, task: &str) {
    let reset = reset.map(iso);
    let _ = with_lock("measures", || {
        let text = read_text(&file()).unwrap_or_default();
        let known = reset.is_some() && text.lines().filter_map(|l| serde_json::from_str::<Value>(l).ok()).any(|l| l.s("provider") == provider && l.at("resetsAt").as_str() == reset.as_deref());
        if !known { write("quota-hebdomadaire", json!({ "provider": provider, "resetsAt": reset, "task": task })); }
        Ok(())
    });
}
/// A release was installed on this machine, or failed and was taken out again (scripts/install-release.sh, through
/// `herdr-projects install-note`): `installed` or `install-failed`, the version, the one before, and why it failed.
pub fn install(ok: bool, version: &str, was: &str, why: &str) {
    let mut what = json!({ "version": version, "was": was, "machine": crate::util::hostname() });
    if !ok { what["why"] = json!(why); }
    write(if ok { "installed" } else { "install-failed" }, what);
}
