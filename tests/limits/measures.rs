//! The measures (`measures.jsonl`, docs/measures.md): one JSON line for each task that ends or stops at a limit of the
//! board's, and for each weekly quota reached.
use crate::common;
use super::usage::{on_11_11, WEEKLY};
use common::pilot::ok;
use common::*;
use serde_json::{json, Value};
use sw::actions::{archive, filing, finish_line};
use sw::json::*;
use sw::store::tasks::patch;

/// The ending, stop and quota lines. Check the timestamp of every line, and compare these without it.
fn lines() -> Vec<Value> {
    let text = std::fs::read_to_string(sw::store::files::data_dir().join("measures.jsonl")).unwrap_or_default();
    text.lines().map(|l| { let mut v: Value = serde_json::from_str(l).unwrap(); assert!(v.as_object_mut().unwrap().remove("at").is_some_and(|a| a.is_string()), "{l}"); v })
        .filter(|v| !["asked", "answered"].contains(&v.s("event"))).collect()
}
fn line(event: &str, id: &str, spent: Value, rounds: Value, stops: [i64; 2]) -> Value {
    json!({ "event": event, "task": id, "repo": "proj", "spent": spent, "rounds": rounds, "stops": { "limite-budget": stops[0], "limite-revue": stops[1] } })
}
fn major() -> Value { json!({ "verdict": { "meets": true, "text": "Looked.", "findings": [{ "severity": "major", "subject": "Wrong", "where": "f.txt", "proof": { "ran": "ran it", "saw": "wrong" } }] } }) }
fn still() -> Value { let mut v = major(); v["verdict"]["findings"][0]["id"] = json!("F1"); v }
fn work(n: i64) -> Value { json!({ "files": { format!("f{n}.txt"): "v\n" }, "commit": format!("v{n}"), "note": "Did it." }) }

#[test]
fn a_merged_task_one_at_each_limit_and_a_weekly_quota_are_four_lines() {
    let w = world_with(Opts { repo: true, settings: json!({ "board.notify": "none", "review.total": 1, "limit.tokens": "500k" }), ..Default::default() });
    let spent = |id: &str, n: i64| patch(id, |t| t.put("spent", json!({ "files": { "c.jsonl": { "n": n } }, "total": n }))).map(|_| ()).unwrap();
    // One merged, its tokens counted.
    w.script(json!({ "worker": [work(1)] }));
    let merged = to_approval(&w, "Merged");
    spent(&merged, 1234);
    finish_line::approve(&merged, None, false).unwrap();
    assert_eq!(settle(&merged).s("stage"), "done");
    // One at the review limit.
    w.script(json!({ "worker": [work(2), work(3)], "reviewer": [major(), still()] }));
    let revue = w.add("Review");
    delegate(&revue);
    for _ in 0..3 { settle(&revue); }
    assert_eq!(task(&revue).at("blocked").s("motif"), "limite-revue", "{}", task(&revue).s("msg"));
    // One at its tokens.
    let budget = super::budget::over(&w);
    assert_eq!(task(&budget).at("blocked").s("motif"), "limite-budget");
    // The weekly quota, told to nobody.
    sw::clock::set(Some(on_11_11(15, 56)));
    w.script(json!({ "worker": [{ "files": { "q.txt": "half\n" }, "commit": "half", "ends": WEEKLY }] }));
    let quota = w.add("Quota");
    delegate(&quota);
    settle(&quota);
    sw::clock::set(Some(on_11_11(16, 2)));
    let look = || { sw::keeper::tick_once(&w.socket, false); sw::housekeeping::housekeeping(&w.socket, sw::housekeeping::Force::Yes); };
    look();
    let revue_spent = task(&revue).at("spent").at("total").clone();
    let want = vec![
        line("merged", &merged, json!(1234), json!({}), [0, 0]),
        line("limite-revue", &revue, revue_spent, json!({ "review": 1 }), [0, 1]),
        line("limite-budget", &budget, json!(600_000), json!({}), [1, 0]),
        json!({ "event": "quota-hebdomadaire", "provider": "Claude", "resetsAt": sw::clock::iso(on_11_11(22, 0)), "task": quota }),
    ];
    assert_eq!(lines(), want);
    look();
    for id in [&merged, &revue, &budget] { settle(id); archive_done(id); }
    assert_eq!(lines(), want, "each once");
    sw::runner::JOBS.with(|j| j.borrow_mut().clear());
}
/// A done one archived is no second end.
fn archive_done(id: &str) { let n = lines().len(); if task(id).s("stage") == "done" { archive::archive(id).unwrap(); assert_eq!(lines().len(), n); } }

#[test]
fn a_task_merged_after_its_stop_keeps_the_rounds_and_the_stop_its_restart_put_back_to_none() {
    let w = world_with(Opts { repo: true, settings: json!({ "review.total": 1 }), ..Default::default() });
    w.script(json!({ "worker": [work(1), work(2)], "reviewer": [major(), still()] }));
    let id = w.add("Anyway");
    delegate(&id);
    for _ in 0..3 { settle(&id); }
    finish_line::approve(&id, None, true).unwrap();
    assert_eq!(settle(&id).s("stage"), "done", "{}", task(&id).at("failure"));
    assert_eq!(sw::finish::rounds::spent(&task(&id)), 0);
    // no limit was said: the tokens are not known
    assert_eq!(lines(), [line("limite-revue", &id, Value::Null, json!({ "review": 1 }), [0, 1]), line("merged", &id, Value::Null, json!({ "review": 1 }), [0, 1])]);
}

#[test]
fn the_round_of_a_fallback_that_could_not_start_is_not_counted_and_rounds_that_cannot_be_read_are_not_known() {
    let w = world();
    let id = w.add("Fallback");
    patch(&id, |t| { t.put("autoRounds", json!({ "n": 1, "why": ["fallback"] })); t.put("handovers", json!([{}])); }).unwrap();
    patch(&id, |t| { t.put("autoRounds", Value::Null); t.put("handovers", json!([])); }).unwrap();
    ok(&["report", &id, "--state", "done"]);
    let bad = w.add("Unreadable");
    patch(&bad, |t| t.put("autoRounds", "x")).unwrap();
    ok(&["report", &bad, "--state", "done"]);
    assert_eq!(lines(), [line("done", &id, Value::Null, json!({}), [0, 0]), line("done", &bad, Value::Null, Value::Null, [0, 0])]);
}

#[test]
fn a_stop_at_the_review_limit_that_is_a_failure_is_one_line() {
    let w = world_with(Opts { repo: true, settings: json!({ "review.total": 0, "review.when": "never" }), ..Default::default() });
    w.script(json!({ "worker": [work(1)] }));
    let id = filing::add(&w.root, "Research", filing::AddOpts { settings: vec![("research.only".into(), json!(true))], ..Default::default() }).unwrap().t("id");
    delegate(&id);
    for _ in 0..3 { settle(&id); sw::housekeeping::housekeeping(&w.socket, sw::housekeeping::Force::Yes); }
    assert_eq!(task(&id).s("stage"), "failed", "{}", task(&id).s("msg"));
    assert_eq!(lines(), [line("limite-revue", &id, Value::Null, json!({}), [0, 1])]);
}

#[test]
fn a_weekly_quota_is_measured_at_once_for_each_reset_whatever_becomes_of_the_task() {
    let w = world_with(Opts { repo: true, settings: json!({ "board.notify": "none" }), ..Default::default() });
    sw::clock::set(Some(on_11_11(15, 56)));
    let cut = || {
        w.script(json!({ "worker": [{ "files": { "q.txt": "half\n" }, "commit": "half", "ends": WEEKLY }] }));
        let id = w.add("Quota");
        delegate(&id);
        settle(&id);
        archive::archive(&id).unwrap(); // before the keeper looked
        id
    };
    let (a, b) = (cut(), cut());
    sw::clock::set(Some(on_11_11(16, 2)));
    sw::keeper::tick_once(&w.socket, false);
    let quota = json!({ "event": "quota-hebdomadaire", "provider": "Claude", "resetsAt": sw::clock::iso(on_11_11(22, 0)), "task": a });
    let gone = |id: &str| line("archived", id, Value::Null, json!({}), [0, 0]);
    assert_eq!(lines(), [quota.clone(), gone(&a), gone(&b)]);
    sw::clock::set(Some(on_11_11(22, 5)));
    cut();
    assert_eq!(lines().iter().filter(|l| l.s("event") == quota.s("event")).count(), 2, "the next one");
    // a time nobody can read: no way to know whether it is the same one, so each cut-off has its line
    let many = |error: &str, n: usize| { sw::limits::quota_told::measure("proj/9", "claude", error, sw::clock::now()); assert_eq!(lines().iter().filter(|l| l.b("provider")).count(), n, "{error}"); };
    many("You've hit your weekly limit · resets soon", 3);
    many("You've hit your weekly limit", 4);
    assert_eq!(lines().last().unwrap(), &json!({ "event": "quota-hebdomadaire", "provider": "Claude", "resetsAt": null, "task": "proj/9" }));
    many("You've hit your session limit · resets 3pm (Europe/Paris)", 4);
}

#[test]
fn a_reviewer_the_weekly_limit_cuts_off_is_a_quota_reached() {
    let w = cut_world("30", json!({ "reviewer.agent": "claude" }));
    w.script(json!({ "worker": [work(1)], "reviewer": [{ "ends": WEEKLY }] }));
    let id = w.add("Review");
    delegate(&id);
    settle(&id);
    assert_eq!(lines().iter().map(|l| (l.t("event"), l.t("task"))).collect::<Vec<_>>(), [("quota-hebdomadaire".to_string(), id.clone())], "{}", task(&id).s("msg"));
}

#[test]
fn a_stop_of_yours_and_one_at_limit_time_are_each_one_line() {
    let w = world();
    w.script(json!({ "worker": vec![json!({ "status": "working" }); 4] }));
    let ids: Vec<String> = (0..2).map(|n| { let id = w.add(&format!("Stop {n}")); delegate(&id); settle(&id); id }).collect();
    for _ in 0..2 { let _ = sw::actions::talk::stop(&ids[0]); }
    sw::limits::reached::stop_at(&ids[1], "time", "2h", 1.0, Default::default()).unwrap();
    for id in &ids { settle(id); assert_eq!(task(id).s("stage"), "stopped"); }
    let stopped = |id: &str| line("stopped", id, Value::Null, json!({}), [0, 0]);
    assert_eq!(lines(), [stopped(&ids[0]), stopped(&ids[1])]);
    // started again and stopped again: one more
    sw::actions::talk::tell(&ids[0], "Go on.", false).unwrap();
    sw::actions::talk::stop(&ids[0]).unwrap();
    assert_eq!(lines().len(), 3);
    sw::runner::JOBS.with(|j| j.borrow_mut().clear());
}

#[test]
fn an_abandoned_task_has_a_line_dropped_archived_or_cleared() {
    let w = world();
    w.script(json!({ "worker": [{ "status": "working" }] }));
    let dropped = w.add("Dropped");
    delegate(&dropped);
    settle(&dropped);
    filing::report(&dropped, filing::Report { state: "dropped".into(), own: "agent", msg: "Nothing to do".into(), ..Default::default() }).unwrap();
    sw::actions::finish_line::finish_anyway(&dropped).unwrap(); // dropped by its agent, ended by you
    let (archived, cleared) = (w.add("Archived"), w.add("Cleared"));
    archive::archive(&archived).unwrap();
    archive::clear(&cleared).unwrap();
    archive::clear(&archived).unwrap(); // it had ended
    assert_eq!(lines(), [line("dropped", &dropped, Value::Null, json!({}), [0, 0]), line("archived", &archived, Value::Null, json!({}), [0, 0]), line("cleared", &cleared, Value::Null, json!({}), [0, 0])]);
    sw::runner::JOBS.with(|j| j.borrow_mut().clear());
}

#[test]
fn a_line_that_cannot_be_written_stops_nothing() {
    let w = world();
    std::fs::create_dir_all(sw::store::files::data_dir().join("measures.jsonl")).unwrap();
    let id = w.add("Goes on");
    ok(&["report", &id, "--state", "done"]);
    assert_eq!(task(&id).s("stage"), "done");
}

#[test]
fn a_release_installed_or_taken_out_is_a_line() {
    let _w = world();
    let all = || std::fs::read_to_string(sw::store::files::data_dir().join("measures.jsonl")).unwrap_or_default();
    let main = |a: &[&str]| sw::cli::main(a.iter().map(|x| x.to_string()).collect());
    assert_eq!(main(&["install-note", "installed", "1.2.46", "1.2.45"]), 0);
    assert_eq!(main(&["install-note", "failed", "1.2.47", "1.2.46", "the", "board", "does", "not", "start"]), 0);
    assert_eq!(main(&["install-note", "maybe", "1.2.47", "1.2.46"]), 1, "a word that is neither: refused");
    let got: Vec<Value> = all().lines().map(|l| { let mut v: Value = serde_json::from_str(l).unwrap(); v.as_object_mut().unwrap().remove("at"); v.as_object_mut().unwrap().remove("machine"); v }).collect();
    assert_eq!(got, vec![
        json!({ "event": "installed", "version": "1.2.46", "was": "1.2.45" }),
        json!({ "event": "install-failed", "version": "1.2.47", "was": "1.2.46", "why": "the board does not start" }),
    ]);
}
