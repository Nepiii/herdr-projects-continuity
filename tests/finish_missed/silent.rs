//! A session the board sent something to that takes no turn for `board.silentAfter` (15 minutes) is told again, twice at
//! most, then its task needs you (silent.rs). Through the keeper's own pass. The frozen case is a real one, without its
//! words: a task whose agent, after a reply, ended its turn with no report on 14/11 at 18:14 and sat there 20 hours.
use crate::common;
use common::*;
use serde_json::{json, Value};
use sw::json::*;

fn keep(w: &World) { sw::keeper::tick_once(&w.socket, false); sw::runner::drain_jobs(&|j, id, x| { sw::jobs::run_job(j, id, x); flush(); }); flush(); }
/// Its look alone: the rest of the pass would start a queued task, or carry a stopped one on.
fn look(w: &World) { sw::silent::tick(&w.socket, &sw::flow::live::board_for(&w.socket), sw::clock::now()); flush(); }
fn minutes(n: i64) { sw::clock::advance(n * 60_000); }
fn relances(w: &World, id: &str) -> usize { prompts(w, task(id).at("link").s("pane")).iter().filter(|p| p.starts_with("Board: no turn")).count() }
fn set(id: &str, v: Value) { sw::store::tasks::set(id, v).unwrap(); }
/// A task whose agent asked, was answered in its terminal and ended its turn with no report.
fn no_report(w: &World) -> String {
    let turn = json!({ "note": "Did it.", "ends": "claude-finished-made", "hook": true, "ready": false });
    w.script(json!({ "worker": [turn, turn, turn, turn, turn, turn] }));
    let id = w.add("Sort the mail");
    delegate(&id);
    settle(&id);
    // It asked, was answered in its own terminal, and ended that turn with no report.
    let pane = task(&id).at("link").t("pane");
    set_status(w, &pane, "working"); settle(&id);
    sw::actions::filing::report(&id, sw::actions::filing::Report { state: "blocked".into(), motif: Some("irreversible".into()), msg: "May it merge?".into(), own: "agent", ..Default::default() }).unwrap_or_else(|e| panic!("{}", e.msg));
    ended(w, &pane); settle(&id);
    assert_eq!(task(&id).s("stage"), "asks");
    set_status(w, &pane, "working"); settle(&id); ended(w, &pane);
    let t = settle(&id);
    assert_eq!(t.s("stage"), "working", "{}", t.s("msg"));
    id
}
/// Its row says why, under needs you.
fn silent_row(id: &str) { let r = row(id); assert!(r.s("state") == "blocked" && r.s("note").starts_with("Session silencieuse"), "{r:?}"); }
/// Its turn ends, as herdr counts it.
fn ended(w: &World, pane: &str) {
    w.patch(|s| { let seq = s.i("seq") + 1; for p in s["panes"].as_array_mut().unwrap() { if p.s("pane_id") == pane { p["agent"]["completion"] = json!(seq); } } });
    set_status(w, pane, "idle");
}
fn the_world() -> World { let w = world_with(Opts { repo: true, settings: json!({ "worker.agent": "claude", "review.when": "never" }), ..Default::default() }); sw::clock::set(Some(sw::clock::now())); w }

#[test]
fn the_agent_that_ended_with_no_report_is_told_again_within_fifteen_minutes() {
    let w = the_world();
    let id = no_report(&w);
    keep(&w); minutes(14); keep(&w);
    assert_eq!(relances(&w, &id), 0);
    minutes(1); keep(&w); keep(&w);
    assert_eq!(relances(&w, &id), 1, "{:?}", prompts(&w, task(&id).at("link").s("pane")));
}

#[test]
fn twice_at_most_then_the_task_needs_you_with_the_reason_and_is_told_no_more() {
    let w = the_world();
    let id = no_report(&w);
    let at_once = |n: i64| { minutes(n); keep(&w); keep(&w); };
    keep(&w);
    for n in 1..=2 {
        at_once(15);
        assert_eq!(relances(&w, &id), n, "at {n}");
        // Its turn (the fake ends it at once) leaves no report again.
        assert_eq!(task(&id).s("stage"), "working");
        at_once(14);
        assert_eq!(relances(&w, &id), n, "14 minutes after reminder {n}");
        minutes(1);
    }
    keep(&w); keep(&w);
    let t = task(&id);
    silent_row(&id);
    assert_eq!(sw::notify::event_of(&t), "needs you");
    let prompted = || calls(&w).iter().filter(|c| c.starts_with("agent prompt ")).count();
    let before = prompted();
    for _ in 0..6 { at_once(20); } // past its hour: it sleeps
    assert_eq!(prompted(), before);
    silent_row(&id);
}

#[test]
fn an_agent_whose_program_is_gone_is_started_again_with_what_waits() {
    let w = the_world();
    let id = no_report(&w);
    let pane = task(&id).at("link").t("pane");
    keep(&w);
    let starts = || calls(&w).iter().filter(|c| c.starts_with("agent start ")).count();
    let before = starts();
    w.patch(|s| { for p in s["panes"].as_array_mut().unwrap() { if p.s("pane_id") == pane { p["agent"] = Value::Null; } } });
    minutes(1); keep(&w); minutes(16); keep(&w); settle(&id);
    assert_eq!(starts(), before + 1);
    let t = task(&id);
    assert!(prompts(&w, t.at("link").s("pane")).iter().any(|p| p.starts_with("Board: no turn")), "{t:?}");
}

#[test]
fn what_is_never_told_again() {
    let cases: Vec<(&str, Value)> = vec![
        ("asks", json!({ "stage": "asks", "kind": "permission" })), ("approval", json!({ "stage": "approval" })), ("plan", json!({ "stage": "plan" })),
        ("other", json!({ "stage": "asks", "kind": "other" })), ("queued", json!({ "stage": "queued" })), ("after", json!({ "stage": "after" })),
        ("stopped", json!({ "stage": "stopped" })), ("done", json!({ "stage": "done" })), ("chat", json!({ "chat": { "at": 1 } })),
        ("provider retry", json!({ "stage": "failed", "failure": { "stage": "agent", "at": 5 }, "waiting": { "for": 5, "who": "agent", "until": 9_999_999_999_999i64, "reason": "overloaded", "tries": 1 } })),
        ("usage limit", json!({ "stage": "failed", "failure": { "stage": "agent", "at": 1, "detail": "You've hit your weekly limit · resets 10pm" } })),
        ("another session's", json!({ "link": { "socket": "/elsewhere/b/herdr.sock", "pane": "x" } })),
    ];
    for (name, patch) in cases {
        let w = the_world();
        let id = no_report(&w);
        let pane = task(&id).at("link").t("pane");
        keep(&w);
        set(&id, patch);
        for _ in 0..4 { minutes(16); look(&w); }
        let n = prompts(&w, &pane).iter().filter(|p| p.starts_with("Board: no turn")).count();
        assert_eq!(n, 0, "{name}");
        assert!(!sw::silent::agent::gave_up(&task(&id)), "{name}");
    }
}

#[test]
fn a_turn_under_way_a_provider_at_its_limit_and_the_setting_none_hold_it() {
    for case in ["turn", "limit", "none", "ready"] {
        let w = the_world();
        let id = no_report(&w);
        let pane = task(&id).at("link").t("pane");
        keep(&w);
        match case {
            "turn" => set_status(&w, &pane, "working"),
            "limit" => { let o = w.add("Other"); set(&o, json!({ "stage": "failed", "agent": "claude", "failure": { "stage": "agent", "at": sw::clock::now(), "detail": "You've hit your weekly limit · try again in 20 hours" } })); }
            "none" => { sw::store::settings::change::set_many(&[("board.silentAfter".into(), json!("none"))], &sw::store::settings::lookup::Scope::default()).unwrap_or_else(|e| panic!("{}", e.msg)); }
            _ => sw::actions::filing::report(&id, sw::actions::filing::Report { state: "ready".into(), msg: "Done".into(), own: "agent", ..Default::default() }).map(|_| ()).unwrap_or_else(|e| panic!("{}", e.msg)),
        }
        for _ in 0..3 { minutes(16); keep(&w); }
        assert_eq!(relances(&w, &id), 0, "{case}");
    }
}

#[test]
fn one_that_takes_no_turn_at_all_on_its_reminders_needs_you_too() {
    let w = the_world();
    let id = no_report(&w);
    let pane = task(&id).at("link").t("pane");
    keep(&w);
    // What is typed in from now on starts no turn: its count of finished turns stands still.
    w.patch(|s| s["swallow"] = json!(99));
    let mut told = 0;
    for _ in 0..70 { minutes(1); keep(&w); told = relances(&w, &id).max(told); }
    let t = task(&id);
    assert_eq!(told, 2, "{:?}", prompts(&w, &pane));
    assert!(sw::notify::event_of(&t) == "needs you", "{} {}", t.s("stage"), t.s("msg"));
    silent_row(&id);
}

#[test]
fn finish_takes_one_that_needs_you_for_its_silence_to_the_finish_line() {
    let w = the_world();
    let id = no_report(&w);
    keep(&w);
    for _ in 0..3 { minutes(16); keep(&w); keep(&w); settle(&id); }
    silent_row(&id);
    sw::actions::finish_line::finish_anyway(&id).unwrap_or_else(|e| panic!("{}", e.msg));
    assert_eq!(settle(&id).s("stage"), "done"); // no review here
}

#[test]
fn a_reminder_that_cannot_be_kept_for_a_program_that_is_gone_is_not_counted_and_arms_nothing() {
    let w = the_world();
    let id = no_report(&w);
    let pane = task(&id).at("link").t("pane");
    keep(&w);
    w.patch(|s| { for p in s["panes"].as_array_mut().unwrap() { if p.s("pane_id") == pane { p["agent"] = Value::Null; } } });
    minutes(1); keep(&w);
    let inbox = sw::store::files::dir_of(&id).join("inbox.jsonl");
    let _ = std::fs::remove_file(&inbox);
    std::fs::create_dir(&inbox).unwrap();
    let before = task(&id);
    minutes(16); look(&w);
    let t = task(&id);
    assert!(t.at("silent").has("n"), "it was tried: {t:?}");
    for k in ["stage", "armedAt", "turnOpen", "turnBy"] { assert_eq!(t.at(k), before.at(k), "{k}"); }
    assert_eq!(t.at("silent").i("n"), 0);
}
