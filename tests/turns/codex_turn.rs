//! A task's Codex agent whose turn passes 30 minutes: interrupted once and told what Claude's wait guard says; a turn
//! within its time, an agent of another kind and a turn somebody else ended are let alone.
use crate::common;
use common::*;
use serde_json::{json, Value};
use std::path::PathBuf;
use sw::agents::measured::{MOST, REFUSED};
use sw::json::*;

const S: i64 = 1_000_000_000;
const T0: i64 = 100_000 * S;
fn file() -> PathBuf { PathBuf::from(std::env::var("CODEX_HOME").unwrap()).join("sessions").join("2026").join("rollout-2026-long.jsonl") }
fn event(kind: &str, turn: &str) -> Value { json!({ "timestamp": "2026-11-24T10:00:00.000Z", "type": "event_msg", "payload": { "type": kind, "turn_id": turn } }) }
fn say(rows: &[Value]) {
    use std::io::Write;
    std::fs::create_dir_all(file().parent().unwrap()).unwrap();
    let mut f = std::fs::OpenOptions::new().create(true).append(true).open(file()).unwrap();
    for r in rows { writeln!(f, "{r}").unwrap(); }
}
fn tick(w: &World, at: i64) { sw::codex_turn::tick(&sw::flow::live::board_for(&w.socket), at); }
fn at_work(kind: &str) -> (World, String) {
    let w = world_with(Opts { repo: true, settings: json!({ "worker.agent": kind, "review.when": "never" }), ..Default::default() });
    w.script(json!({ "worker": [{ "status": "working" }, { "status": "working" }, { "status": "working" }] }));
    let id = w.add("Long work");
    delegate(&id);
    assert_eq!(settle(&id).s("stage"), "working");
    say(&[event("task_started", "t1")]);
    sw::store::tasks::set(&id, json!({ "transcript": file().display().to_string() })).unwrap();
    (w, id)
}
fn pane(id: &str) -> String { task(id).at("link").t("pane") }
fn keys(w: &World, id: &str) -> usize { agent_of(w, &pane(id)).arr("keys").len() }
fn told(w: &World, id: &str) -> usize { prompts(w, &pane(id)).iter().filter(|p| p.starts_with(REFUSED)).count() }
/// Looks every 15 seconds, up to this many seconds after the first.
fn run(w: &World, from: i64, secs: i64) { for k in 0..=secs / 15 { tick(w, from + k * 15 * S); } }

#[test]
fn a_turn_past_its_cap_is_interrupted_and_told_what_claudes_is() {
    let (w, id) = at_work("codex");
    run(&w, T0, MOST / S);
    assert_eq!((keys(&w, &id), told(&w, &id)), (0, 0), "30 minutes exactly pass");
    tick(&w, T0 + MOST + 15 * S);
    assert_eq!((keys(&w, &id), told(&w, &id)), (1, 0));
    set_status(&w, &pane(&id), "working"); // the key did nothing (the fake herdr shows it at rest after one)
    tick(&w, T0 + MOST + 20 * S);
    assert_eq!(keys(&w, &id), 1, "not pressed again at once");
    tick(&w, T0 + MOST + 30 * S);
    assert_eq!(keys(&w, &id), 2, "still at work: pressed again");
    say(&[event("turn_aborted", "t1")]);
    // As herdr shows a real interrupted Codex: at rest, one more turn counted.
    w.patch(|s| { let seq = s.i("seq") + 1; for p in s["panes"].as_array_mut().unwrap() { if p.s("pane_id") == pane(&id) { p["agent"]["completion"] = json!(seq); } } });
    set_status(&w, &pane(&id), "idle");
    settle(&id);
    for k in 31..40 { tick(&w, T0 + MOST + k * S); }
    assert_eq!((keys(&w, &id), told(&w, &id)), (2, 1));
    assert_eq!((task(&id).s("stage"), row(&id).s("state")), ("working", "working"));
    // Its next turn has its own 30 minutes.
    say(&[event("task_started", "t2")]);
    set_status(&w, &pane(&id), "working");
    run(&w, T0 + MOST + 60 * S, MOST / S);
    assert_eq!((keys(&w, &id), told(&w, &id)), (2, 1));
}

#[test]
fn a_normal_turn_is_let_alone() {
    let (w, id) = at_work("codex");
    for turn in ["t1", "t2", "t3"] {
        if turn != "t1" { say(&[event("task_started", turn)]); }
        run(&w, T0, 1500);
        say(&[event("task_complete", turn)]);
        tick(&w, T0 + 1515 * S);
        assert_eq!(task(&id).at("codexTurn"), &Value::Null);
    }
    assert_eq!((keys(&w, &id), told(&w, &id)), (0, 0));
}

#[test]
fn another_kind_of_agent_is_let_alone() {
    let (w, id) = at_work("claude");
    run(&w, T0, 4 * MOST / S);
    assert_eq!((keys(&w, &id), told(&w, &id)), (0, 0));
    assert_eq!(task(&id).at("codexTurn"), &Value::Null);
}

#[test]
fn a_dialog_and_a_machine_started_again_add_nothing() {
    let (w, id) = at_work("codex");
    tick(&w, T0);
    set_status(&w, &pane(&id), "blocked");
    run(&w, T0 + 15 * S, 2 * MOST / S);
    assert_eq!(keys(&w, &id), 0, "a dialog");
    set_status(&w, &pane(&id), "working");
    tick(&w, 500 * S);
    run(&w, 515 * S, MOST / S - 60);
    assert_eq!(keys(&w, &id), 0, "the clock starts again from 0");
    run(&w, 515 * S + MOST, 60);
    assert!(keys(&w, &id) > 0, "what was used before counts on");
}

#[test]
fn a_turn_that_ended_by_itself_or_long_ago_is_told_nothing() {
    for (how, after) in [("task_complete", 1), ("turn_aborted", 200)] {
        let (w, id) = at_work("codex");
        run(&w, T0, MOST / S + 15);
        assert_eq!(keys(&w, &id), 1);
        say(&[event(how, "t1")]);
        tick(&w, T0 + MOST + (15 + after) * S);
        assert_eq!(told(&w, &id), 0, "{how}");
        assert_eq!(task(&id).at("codexTurn"), &Value::Null);
        drop(w);
    }
}

#[test]
fn a_turn_whose_start_is_out_of_the_part_read_goes_on() {
    let (w, id) = at_work("codex");
    tick(&w, T0);
    say(&vec![json!({ "timestamp": "2026-11-24T10:00:00.000Z", "type": "response_item", "payload": { "type": "x", "text": "y".repeat(1000) } }); 900]);
    run(&w, T0 + 15 * S, MOST / S + 15);
    assert!(keys(&w, &id) > 0);
    assert_eq!(task(&id).at("codexTurn").s("turn"), "t1");
}

#[test]
fn a_report_already_given_is_not_cut_off() {
    let (w, id) = at_work("codex");
    run(&w, T0, MOST / S);
    ready(&id);
    tick(&w, T0 + MOST + 15 * S);
    assert_eq!((keys(&w, &id), told(&w, &id)), (0, 0));
}

#[test]
fn an_agent_at_rest_is_never_interrupted_though_its_file_has_no_end() {
    let (w, id) = at_work("codex");
    set_status(&w, &pane(&id), "idle");
    run(&w, T0, 2 * MOST / S);
    assert_eq!((keys(&w, &id), told(&w, &id)), (0, 0));
}

#[test]
fn another_sessions_and_a_chat_are_let_alone() {
    for patch in [json!({ "link": { "socket": "/elsewhere/b/herdr.sock", "pane": "x" } }), json!({ "chat": { "at": 1 } })] {
        let (w, id) = at_work("codex");
        let was = pane(&id);
        sw::store::tasks::set(&id, patch.clone()).unwrap();
        run(&w, T0, 2 * MOST / S);
        assert!(agent_of(&w, &was).arr("keys").is_empty() && task(&id).at("codexTurn").is_null(), "{patch}");
    }
}

#[test]
fn a_first_turn_whose_conversation_nobody_named_yet_is_found() {
    let (w, id) = at_work("codex");
    let t = task(&id);
    let cwd = std::fs::canonicalize(sw::store::repos::cwd_of(&t)).unwrap();
    let at = sw::clock::iso(sw::clock::now());
    std::fs::remove_file(file()).unwrap();
    say(&[json!({ "timestamp": at, "type": "session_meta", "payload": { "id": "long", "cwd": cwd.display().to_string(), "source": "cli" } }),
        json!({ "timestamp": at, "type": "response_item", "payload": { "type": "message", "role": "user", "content": [{ "type": "input_text", "text": sw::delegate::task_line(&t) }] } }),
        event("task_started", "t1")]);
    sw::store::tasks::set(&id, json!({ "transcript": null, "session": null })).unwrap();
    run(&w, T0, MOST / S + 15);
    assert_eq!(keys(&w, &id), 1);
}

#[test]
fn a_new_turn_whose_start_is_out_of_the_end_of_the_file_starts_from_nothing() {
    let (w, id) = at_work("codex");
    run(&w, T0, MOST / S - 15);
    say(&[event("task_complete", "t1"), event("task_started", "t2")]);
    say(&vec![json!({ "timestamp": "2026-11-24T10:00:00.000Z", "type": "response_item", "payload": { "type": "x", "text": "y".repeat(1000) } }); 900]);
    tick(&w, T0 + MOST + 15 * S);
    assert_eq!((keys(&w, &id), task(&id).at("codexTurn").t("turn")), (0, "t2".to_string()));
    run(&w, T0 + MOST + 30 * S, MOST / S - 60);
    assert_eq!(keys(&w, &id), 0);
}

#[test]
fn a_dialog_between_two_looks_is_not_the_turns_time() {
    let (w, id) = at_work("codex");
    tick(&w, T0);
    run(&w, T0 + 10 * S, 1785); // the last look at 1795 s
    for k in 1..=14 { set_status(&w, &pane(&id), "blocked"); tick(&w, T0 + (1795 + k) * S); }
    set_status(&w, &pane(&id), "working");
    for k in 15..=17 { tick(&w, T0 + (1795 + k) * S); }
    assert_eq!(keys(&w, &id), 0, "{}", task(&id).at("codexTurn"));
    run(&w, T0 + 1813 * S, 45);
    assert!(keys(&w, &id) > 0, "its work counts on: {}", task(&id).at("codexTurn"));
}

#[test]
fn a_pane_the_task_left_since_it_was_looked_at_gets_no_key() {
    for other in ["link", "terminal"] {
        let (w, id) = at_work("codex");
        run(&w, T0, MOST / S);
        let was = pane(&id);
        let rows = sw::flow::live::board_for(&w.socket);
        if other == "link" { sw::store::tasks::update(&id, |t| { t.obj_mut("link").put("pane", "new-pane"); Ok(sw::store::tasks::Change::Write) }).unwrap(); }
        else { w.patch(|s| for p in s["panes"].as_array_mut().unwrap() { if p.s("pane_id") == was { p["agent"]["terminal"] = json!("another"); p["terminal_id"] = json!("another"); p["terminal"] = json!("another"); } }); }
        sw::codex_turn::tick(&rows, T0 + MOST + 15 * S);
        assert!(agent_of(&w, &was).arr("keys").is_empty(), "{other}");
    }
}

#[test]
fn an_agent_that_came_to_rest_since_it_was_looked_at_gets_no_key() {
    let (w, id) = at_work("codex");
    run(&w, T0, MOST / S);
    let rows = sw::flow::live::board_for(&w.socket);
    let p = pane(&id);
    w.patch(|s| for x in s["panes"].as_array_mut().unwrap() { if x.s("pane_id") == p { x["agent"]["status"] = json!("idle"); } });
    sw::codex_turn::tick(&rows, T0 + MOST + 15 * S);
    assert_eq!(keys(&w, &id), 0);
}

#[test]
fn a_time_nobody_looked_is_not_counted() {
    let (w, id) = at_work("codex");
    tick(&w, T0);
    run(&w, T0 + 2 * MOST, 60);
    assert_eq!(keys(&w, &id), 0);
}

/// Behaviour alone, through the keeper's own pass on the test's clock: this one compiles and fails on main.
#[test]
fn through_the_keeper_a_turn_too_long_is_interrupted() {
    let (w, id) = at_work("codex");
    sw::clock::set(Some(sw::clock::now()));
    for k in 0..124 {
        sw::clock::advance(15_000);
        sw::keeper::tick_once(&w.socket, false);
        if k == 115 { assert_eq!(keys(&w, &id), 0, "29 minutes"); }
    }
    let n = keys(&w, &id);
    sw::clock::set(None);
    assert!(n > 0, "a turn of 31 minutes was not interrupted");
}

#[test]
fn a_dialog_already_there_at_the_first_blocked_look_adds_nothing() {
    let (w, id) = at_work("codex");
    run(&w, T0, 1800);
    set_status(&w, &pane(&id), "blocked");
    tick(&w, T0 + 1801 * S);
    set_status(&w, &pane(&id), "working");
    tick(&w, T0 + 1802 * S);
    tick(&w, T0 + 1803 * S);
    assert_eq!(keys(&w, &id), 0, "{}", task(&id).at("codexTurn"));
}

#[test]
fn a_dialog_come_and_gone_between_two_looks_adds_nothing() {
    for status in ["blocked", "idle"] {
        let (w, id) = at_work("codex");
        run(&w, T0, 1800);
        set_status(&w, &pane(&id), status);
        set_status(&w, &pane(&id), "working");
        tick(&w, T0 + 1815 * S);
        assert_eq!(keys(&w, &id), 0, "{status} {}", task(&id).at("codexTurn"));
    }
}

/// The fake herdr, with the task moved to another pane while `agent get` is answered.
struct Moving { inner: std::rc::Rc<dyn sw::herdr::cli::Fake>, id: String }
impl sw::herdr::cli::Fake for Moving {
    fn run(&self, args: &[String], input: &str) -> sw::herdr::cli::Ran {
        let r = self.inner.run(args, input);
        if args.len() > 1 && args[0] == "agent" && args[1] == "get" { sw::store::tasks::update(&self.id, |t| { t.obj_mut("link").put("pane", "new-pane"); Ok(sw::store::tasks::Change::Write) }).unwrap(); }
        r
    }
}
#[test]
fn a_task_moved_to_another_pane_while_herdr_answers_gets_no_key_in_the_old_one() {
    let (w, id) = at_work("codex");
    run(&w, T0, 1800);
    let (was, rows, inner) = (pane(&id), sw::flow::live::board_for(&w.socket), sw::herdr::cli::fake().unwrap());
    sw::herdr::cli::set_fake(Some(std::rc::Rc::new(Moving { inner: inner.clone(), id: id.clone() })));
    sw::codex_turn::tick(&rows, T0 + MOST + 15 * S);
    sw::herdr::cli::set_fake(Some(inner));
    assert_eq!(pane(&id), "new-pane", "herdr was asked");
    assert!(agent_of(&w, &was).arr("keys").is_empty());
}
