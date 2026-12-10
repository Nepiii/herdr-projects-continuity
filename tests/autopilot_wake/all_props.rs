//! Under `approve.coordinator yes`, the whole of a coordinator's reach as properties (docs/autopilot.md): every
//! command that sends a task back counts against `autopilot.retries`, at the review limit too; every task of its area
//! that waits for someone (fails, asks, is blocked, waits for a merge's yes, held or not) needs it; of every coordinator
//! of this machine, in every herdr session, one at most looks after a task, of the task's own session once it has an
//! agent there, and never one whose session's board no longer looks; and its retry of a task whose review failed
//! sends the review with its note, never without that setting.
use super::on_and_quiet;
use crate::common;
use common::pilot::*;
use common::*;
use serde_json::{json, Value};
use sw::coordinator::co::Co;
use sw::json::*;

const QUIET: [&str; 8] = ["--autopilot.every", "none", "--autopilot.when", "stuck", "--autopilot.gap", "1m", "--autopilot.startAtOnce", "no"];
fn yes(on: bool) { unsafe { std::env::remove_var("HERDR_PANE_ID"); } if on { ok(&["set", "approve.coordinator", "yes"]); } else { ok(&["unset", "approve.coordinator"]); } }
fn limit(stage: &str) -> Value { json!({ "stage": stage, "failure": { "title": "x" }, "review": { "score": 2, "recommend": false, "text": "Fix it." }, "blocked": { "motif": "limite-revue", "msg": "Stopped" } }) }

#[test]
fn with_its_retries_used_every_command_that_sends_a_task_back_is_refused_at_the_review_limit_too() {
    let w = pilot_world();
    yes(true);
    let states = [json!({ "stage": "failed", "failure": { "title": "x" } }), json!({ "stage": "approval", "review": { "score": 2, "recommend": false, "text": "Fix it." } }), limit("failed"), limit("approval")];
    let ids: Vec<String> = states.iter().enumerate().map(|(n, s)| { let id = w.add(&format!("Yours {n}")); sw::store::tasks::set(&id, s.clone()).unwrap(); id }).collect();
    crate::autopilot_turn::in_wake(&w, &["--autopilot.startAtOnce", "no", "--autopilot.retries", "0"]);
    for id in &ids { for cmd in ["retry", "review", "fix"] {
        let e = refused(&[cmd, id]);
        assert!(e.contains("Its retries of that task are used"), "{cmd} {id} ({}): {e}", task(id).s("stage"));
    } }
    in_pane(&w, "");
}

#[test]
fn every_task_of_its_area_that_waits_for_someone_needs_it_and_no_other() {
    let w = pilot_world();
    yes(true);
    let co = proj(&w);
    on_and_quiet(&w, &co, &QUIET);
    let needs = [json!({ "stage": "failed" }), json!({ "stage": "failed", "failure": { "auth": true } }), json!({ "stage": "nosummary" }), json!({ "stage": "stopped", "limitStop": { "what": "time" } }),
        json!({ "stage": "approval" }), json!({ "stage": "approval", "risk": { "class": "risqué" } }), json!({ "stage": "approval", "syncBlocked": { "why": "conflict" } }), json!({ "stage": "approval", "mergeFailed": true }),
        json!({ "stage": "approval", "prFailure": { "title": "x" } }), json!({ "stage": "approval", "failure": { "title": "x" } }), json!({ "stage": "approval", "review": { "recommend": false } }),
        json!({ "stage": "asks", "kind": "question" }), json!({ "stage": "asks", "kind": "auth" }), json!({ "stage": "asks", "kind": "other" }), json!({ "stage": "reviewneeds" })];
    let none = [json!({ "stage": "todo" }), json!({ "stage": "working" }), json!({ "stage": "done" }), json!({ "stage": "asks", "kind": "permission" }), json!({ "stage": "plan" }), json!({ "stage": "failed", "archivedAt": 1 })];
    let id = w.add("Yours");
    for (s, want) in needs.iter().map(|s| (s, true)).chain(none.iter().map(|s| (s, false))) {
        let mut t = task(&id);
        for k in ["failure", "syncBlocked", "mergeFailed", "prFailure", "review", "risk", "kind", "limitStop", "archivedAt"] { t.remove(k); }
        for (k, v) in s.as_object().unwrap() { t.put(k, v.clone()); }
        assert_eq!(sw::autopilot::care::need_by(&co, &record(&co), &t, false).is_some(), want, "{s}");
    }
}

#[test]
fn of_every_coordinator_of_this_machine_in_every_herdr_session_one_at_most_looks_after_a_task() {
    let w = pilot_world();
    yes(true);
    let id = w.add("Yours");
    let t = task(&id);
    let named = w.base.join("sessions").join("named").join("herdr.sock").display().to_string();
    let all: Vec<Co> = [&w.socket, &named].iter().flat_map(|s| [Co::project(s, "proj"), Co::machine(s), Co::top(s)]).collect();
    let set = |c: &Co, on: bool, own: bool| sw::autopilot::record::change(c, |ap, _| {
        ap.put("on", on); ap.put("tasks", json!([])); ap.put("lookedAt", sw::clock::now());
        if own { sw::autopilot::record::own_task(ap, &id, "started", 0); }
        true }).unwrap();
    // every set of coordinators on, and each of them (or none) holding the task as its own
    for mask in 0u32..(1 << all.len()) {
        for owner in std::iter::once(None).chain((0..all.len()).map(Some)) {
            for (n, c) in all.iter().enumerate() { set(c, mask & (1 << n) != 0, owner == Some(n)); }
            let by: Vec<usize> = (0..all.len()).filter(|&n| sw::autopilot::all::looks_after(&all[n], &t)).collect();
            let want = if mask == 0 { 0 } else { 1 };
            assert_eq!(by.len(), want, "on {mask:06b}, owner {owner:?}: {by:?}");
            if let Some(o) = owner.filter(|o| mask & (1 << o) != 0) { assert_eq!(by, vec![o], "on {mask:06b}: its owner"); }
        }
    }
}

#[test]
fn a_task_with_an_agent_in_a_session_is_looked_after_there_and_never_by_a_coordinator_no_board_runs_for() {
    let w = pilot_world();
    yes(true);
    let id = w.add("Yours");
    let named = w.base.join("sessions").join("named").join("herdr.sock").display().to_string();
    let all: Vec<Co> = [&w.socket, &named].iter().flat_map(|s| [Co::project(s, "proj"), Co::machine(s), Co::top(s)]).collect();
    let set = |c: &Co, on: bool, at: i64| sw::autopilot::record::change(c, |ap, _| { ap.put("on", on); ap.put("tasks", json!([])); ap.put("lookedAt", at); true }).unwrap();
    let now = sw::clock::now();
    // its agent lives in the named session: only a coordinator there may act on it
    sw::store::tasks::set(&id, json!({ "link": { "socket": named, "pane": "p1" } })).unwrap();
    let t = task(&id);
    for mask in 1u32..(1 << all.len()) {
        for (n, c) in all.iter().enumerate() { set(c, mask & (1 << n) != 0, now); }
        let by: Vec<usize> = (0..all.len()).filter(|&n| sw::autopilot::all::looks_after(&all[n], &t)).collect();
        let there = mask & 0b111000 != 0;
        assert_eq!(by.len(), usize::from(there), "on {mask:06b}: {by:?}");
        assert!(by.iter().all(|&n| n >= 3), "on {mask:06b}: {by:?} not of its session");
    }
    // no agent yet: a coordinator whose board stopped looking (a session closed, its record left on) takes nothing
    sw::store::tasks::set(&id, json!({ "link": null })).unwrap();
    let t = task(&id);
    for (n, c) in all.iter().enumerate() { set(c, n == 0 || n == 3, if n == 3 { now } else { now - 3_600_000 }); }
    let by: Vec<usize> = (0..all.len()).filter(|&n| sw::autopilot::all::looks_after(&all[n], &t)).collect();
    assert_eq!(by, vec![3], "the one whose board still looks, though another is nearer by name");
}

#[test]
fn its_retry_of_a_task_whose_review_failed_sends_the_review_with_its_note_and_only_under_approve_coordinator_yes() {
    let w = pilot_world();
    let co = crate::autopilot_turn::in_wake(&w, &["--autopilot.startAtOnce", "no", "--autopilot.retries", "5"]);
    let mut sc = w.fake.script.borrow().clone(); sc["worker"] = json!([step(1), step(2), step(3), step(4), step(5)]); w.script(sc);
    ok(&["add", "Mine", "--repo", "proj"]);
    let id = sw::store::tasks::list(Default::default()).into_iter().find(|t| t.s("title") == "Mine").unwrap().t("id");
    ok(&["delegate", &id]);
    assert_eq!(settle(&id).s("stage"), "approval");
    in_pane(&w, "");
    let failed = |id: &str| { let head = task(id).at("reviewedHead").clone(); sw::store::tasks::set(id, json!({ "stage": "approval", "review": { "score": 2, "recommend": false, "text": "Fix the index.", "head": head } })).unwrap(); };
    let told = |id: &str| prompts(&w, task(id).at("link").s("pane"));
    for (on, note) in [(false, ""), (false, "Use the existing index generator."), (true, ""), (true, "Use the existing index generator.")] {
        yes(on);
        failed(&id);
        assert!(sw::status_words::review_failed(&task(&id)));
        let before = told(&id).len();
        // yours, in your own shell: as before, whatever the setting
        assert!(cli(&["retry", &id, note]).is_err());
        in_pane(&w, &pane_of(&co));
        match cli(&["retry", &id, note]) {
            Ok((_, said)) => {
                assert!(on, "without approve.coordinator yes it went through: {said}");
                let last = told(&id).last().cloned().unwrap_or_default();
                assert!(last.contains("Fix the index.") && last.contains(note), "{last}");
            }
            Err(e) => { assert!(!on, "{}", e.msg); assert_eq!(told(&id).len(), before, "nothing sent"); }
        }
        in_pane(&w, "");
    }
}
