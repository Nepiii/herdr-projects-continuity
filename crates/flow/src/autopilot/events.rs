//! The board events that wake a coordinator on autopilot (`autopilot.when`), in its area: `done` (a task was merged or
//! done), `stuck` (a task it may look after starts to need looking after: once for each state, stuck_once.rs) and
//! `added` (a task was added by anyone but this coordinator), `approval` (a task began to wait for approval: approval.rs,
//! said once and in its stead of `stuck`). Each is read off the tasks as they stand and fired once:
//! what was seen is kept in its record (`seen`), and the first look after it was turned on only takes note. A task
//! that starts to need looking after once its retries are used is left to you instead, and wakes nothing; under
//! `approve.coordinator yes` it wakes it once more, `relances épuisées`, and then no more (all.rs).
use super::care::{added_by, in_area, need_by};
use super::record::{task_rec, with_task};
use crate::coordinator::co::Co;
use crate::json::*;

/// What is so of a task now, one mark per thing that wakes.
fn marks_of(co: &Co, ap: &Obj, t: &Obj, approve: bool) -> Vec<String> {
    let mut out = vec!["added".to_string()];
    if t.b("mergedAt") || t.s("stage") == "done" { out.push("done".into()); }
    if let Some(w) = need_by(co, ap, t, approve) { out.push(format!("stuck:{w}")); }
    out
}
/// A reason to wake, as kept: why (`on`, `timer`, `done`, `stuck`, `added`, `approval`), the task, and its words in plain words
/// (`AFS-4 finished`, `AFS-4 is stuck`, `AFS-4 has a question`, `AFS-4 is ready to approve`, `AFS-4 was added`).
pub fn reason(why: &str, task: &str, words: &str) -> Value { json!({ "why": why, "task": task, "words": words }) }
/// The task as its reason names it: `HSW-84`.
fn tag(id: &str) -> String { crate::store::keys::say_id(id, &crate::store::keys::repo_keys()) }
/// What happened since the last look: the reasons it wakes for (of those `when` names), the tasks now left to you,
/// and what is seen now. `retries`: autopilot.retries.
pub fn look(co: &Co, ap: &mut Obj, board: &[Obj], when: &str, approve: bool, retries: i64) -> Vec<Value> {
    let first = !ap.at("seen").is_object();
    let seen = ap.o("seen").cloned().unwrap_or_default();
    let mut next = Obj::new();
    let mut out = vec![];
    let wants = |w: &str| when.split_whitespace().any(|x| x == w);
    // Waits for approval since the last look: said as that, not as `stuck` too.
    let approvals = super::approval::fresh(co, ap, board);
    let waiting = |id: &str| wants(super::approval::EVENT) && approvals.iter().any(|t| t.s("id") == id);
    // The oldest first, then by number: the reasons of one wake are said in the order things happened.
    let mut area: Vec<&Obj> = board.iter().filter(|t| in_area(co, t)).collect();
    area.sort_by(|a, b| (a.i("created"), a.s("host"), a.i("n"), a.s("id")).cmp(&(b.i("created"), b.s("host"), b.i("n"), b.s("id"))));
    for t in area {
        let id = t.t("id");
        // Another machine's task of its own, seen over: its slot is free also once that machine is heard no more.
        if t.b("host") && super::care::over(t) && task_rec(ap, &id).map(|r| !r.b("over")).unwrap_or(false) { with_task(ap, &id, |r| { r.put("over", true); }); }
        let marks = marks_of(co, ap, t, approve);
        let had: Vec<String> = seen.get(&id).map(strings).unwrap_or_default();
        next.put(&id, marks.clone());
        // Once for each state (stuck_once.rs): a need seen before any was kept (an older version, the first look) is
        // taken note of; one in the state its last wake said wakes nothing, however often it left it and came back.
        let need = marks.iter().find_map(|m| m.strip_prefix("stuck:")).map(str::to_string);
        let state = need.as_deref().map(|w| super::stuck_once::state_of(w, t)).unwrap_or_default();
        if need.is_none() { super::stuck_once::went_on(ap, t); }
        else if !super::stuck_once::known(ap, &id) && (first || had.iter().any(|m| m.starts_with("stuck:"))) { super::stuck_once::keep(ap, &id, &state); }
        let again = need.is_some() && super::stuck_once::fresh(ap, &id, &state);
        // Never seen and from before it was turned on (another machine's, heard only now): nothing new happened.
        if first || t.b("archivedAt") || (had.is_empty() && t.i("created") < ap.i("since")) { continue; }
        for m in marks.iter().filter(|m| !had.contains(m) || (again && m.starts_with("stuck:"))) {
            let count = out.len();
            match m.split(':').next().unwrap_or("") {
                "added" if !added_by(co, t) && wants("added") => out.push(reason("added", &id, &format!("{} was added", tag(&id)))),
                "done" if wants("done") => out.push(reason("done", &id, &format!("{} finished", tag(&id)))),
                "stuck" => {
                    let w = m.split(':').nth(1).unwrap_or("");
                    if !again { continue; }
                    super::stuck_once::keep(ap, &id, &state);
                    if waiting(&id) { continue; }
                    // Failing or asking again once its retries are used: yours from now on. Under `approve.coordinator
                    // yes` that wakes it once more, said so.
                    let spent = w != "yes" && super::all::retries(ap, &id) >= retries;
                    if spent && (super::all::spent(ap, &id) || !super::all::looks_after(co, t)) { super::all::mark_spent(ap, &id); continue; }
                    if spent { super::all::mark_spent(ap, &id); }
                    let said = super::care::said(w);
                    if wants("stuck") { out.push(reason("stuck", &id, &format!("{} {said}{}", tag(&id), if spent { format!(" ({})", super::all::SPENT) } else { String::new() }))); }
                }
                _ => {}
            }
            if out.len() > count {
                // The event itself, for the board (coordinator/task_news.rs): the task may go on before it is said.
                let n = crate::coordinator::task_news::news_of(t);
                if let Some(r) = out.last_mut() { r["event"] = json!(n); r["need"] = json!(m.split_once(':').map(|x| x.1).unwrap_or(if m == "done" { "done" } else { "" })); r["item"] = if n.is_empty() { Value::Null } else { crate::coordinator::announce::item(t, n) }; r["news"] = json!(if n.is_empty() { String::new() } else { crate::coordinator::task_news::words_of(t, n) }); }
            }
        }
    }
    if wants(super::approval::EVENT) && !first {
        for t in &approvals {
            let mut r = reason(super::approval::EVENT, t.s("id"), &super::approval::wake_words(t));
            let n = crate::coordinator::task_news::news_of(t);
            r["event"] = json!(n); r["need"] = json!("yes"); r["item"] = crate::coordinator::announce::item(t, n); r["news"] = json!(crate::coordinator::task_news::words_of(t, n));
            out.push(r);
        }
    }
    super::stuck_once::prune(ap, &next);
    ap.put("seen", next);
    // Its board still looks (all.rs): said again once a minute, well inside STALE_MS, not at each tick (a write a second).
    if crate::clock::now() - ap.i("lookedAt") >= 60_000 { ap.put("lookedAt", crate::clock::now()); }
    out
}
