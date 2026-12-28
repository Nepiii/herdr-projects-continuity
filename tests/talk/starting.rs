//! A message to a task whose agent is not up yet (queued, starting, setting up, its program coming up, started again) is
//! kept and handed over once, in order, with no second start; and `retry` of a task whose agent has exited.
use crate::common;
use common::*;
use serde_json::{json, Value};
use sw::actions::{finish_line, talk};
use sw::json::*;

mod yes;

fn say(id: &str, text: &str) -> String { talk::tell_as(id, text, false, true).unwrap_or_else(|e| panic!("tell {id}: {}", e.msg)).msg }
fn quiet() -> World { let w = world_with(Opts { repo: true, settings: json!({ "review.when": "never" }), ..Default::default() }); w.script(json!({ "worker": [{ "status": "working" }] })); w }
fn stage(id: &str) -> String { task(id).t("stage") }
fn put_stage(id: &str, s: &str) { sw::store::tasks::patch(id, |t| { t.put("stage", s); }).unwrap(); }
fn during_start(f: impl FnOnce() + 'static) { common::agents::ON_START.with(|c| *c.borrow_mut() = Some(Box::new(f))); }
/// Everything its agent was given, in one text.
fn given(w: &World, id: &str) -> String { prompts(w, task(id).at("link").s("pane")).join("\n=====\n") }
fn once_in_order(all: &str, words: &[&str]) {
    let mut from = 0;
    for x in words {
        assert_eq!(all.matches(x).count(), 1, "{x} once in:\n{all}");
        let at = all.find(x).unwrap(); assert!(at >= from, "{x} out of order in:\n{all}"); from = at;
    }
}
fn exits(w: &World, id: &str) { let p = task(id).at("link").t("pane"); w.patch(|s| for x in s["panes"].as_array_mut().unwrap() { if x.s("pane_id") == p { x["agent"] = Value::Null; } }); }
/// Its conversation as Claude Code saves it, so that it can be resumed.
fn saved(id: &str) {
    let dir = std::path::PathBuf::from(std::env::var("CLAUDE_CONFIG_DIR").unwrap()).join("projects").join("x");
    std::fs::create_dir_all(&dir).unwrap();
    let row = json!({ "type": "user", "timestamp": sw::clock::iso(sw::clock::now()), "message": { "role": "user", "content": "Go" } });
    std::fs::write(dir.join(format!("{}.jsonl", task(id).s("session"))), format!("{row}\n")).unwrap();
}

#[test]
fn a_message_to_a_queued_task_is_kept_and_goes_in_with_its_start() {
    let w = world_with(Opts { repo: true, settings: json!({ "review.when": "never", "board.agents": 1 }), ..Default::default() });
    w.script(json!({ "worker": [{ "status": "working" }, { "status": "working" }] }));
    let (first, id) = (w.add("First"), w.add("Second"));
    delegate(&first); settle(&first);
    delegate(&id);
    assert_eq!(stage(&id), "queued");
    let said = say(&id, "WORD-ONE");
    assert!(said.contains("kept") && !said.contains("exited"), "{said}");
    say(&id, "WORD-TWO");
    assert_eq!(stage(&id), "queued");
    settle(&id);
    assert_eq!((stage(&id).as_str(), starts(&w).len()), ("queued", 1), "it still waits for its slot");
    talk::stop(&first).unwrap();
    sw::actions::start::start_queued(&w.socket);
    settle(&id);
    assert_eq!((stage(&id).as_str(), starts(&w).len()), ("working", 2));
    once_in_order(&given(&w, &id), &["role: agent", "WORD-ONE", "WORD-TWO"]);
}

#[test]
fn messages_while_it_starts_and_sets_up_change_no_stage_and_start_nothing_more() {
    for (at, ran) in [("starting", false), ("setup", false), ("starting", true), ("setup", true)] {
        let w = quiet();
        let id = w.add("Starts");
        delegate(&id);
        // one that ran before has a pane, with no agent in it
        if ran { settle(&id); talk::stop(&id).unwrap(); exits(&w, &id); w.script(json!({ "worker": [{ "status": "working" }] })); delegate(&id); }
        assert_eq!(stage(&id), "starting");
        put_stage(&id, at);
        for x in ["WORD-ONE", "WORD-TWO", "WORD-THREE"] { let said = say(&id, x); assert!(said.contains("kept"), "{at}: {said}"); assert_eq!(stage(&id), at); }
        put_stage(&id, "starting"); // where its job takes it from
        settle(&id);
        assert_eq!((stage(&id).as_str(), starts(&w).len(), row(&id).s("state")), ("working", 1 + ran as usize, "working"), "{at} {ran}");
        once_in_order(&given(&w, &id), &["role: agent", "WORD-ONE", "WORD-TWO", "WORD-THREE"]);
    }
}

#[test]
fn messages_while_its_program_comes_up_go_in_with_its_first_prompt() {
    let w = quiet();
    let id = w.add("Comes up");
    delegate(&id);
    say(&id, "WORD-ONE");
    let me = id.clone();
    during_start(move || for x in ["WORD-TWO", "WORD-THREE"] { say(&me, x); assert_eq!(stage(&me), "starting"); });
    settle(&id);
    assert_eq!((stage(&id).as_str(), starts(&w).len()), ("working", 1));
    assert_eq!(prompts(&w, task(&id).at("link").s("pane")).len(), 1);
    once_in_order(&given(&w, &id), &["role: agent", "WORD-ONE", "WORD-TWO", "WORD-THREE"]);
}

#[test]
fn a_message_while_an_exited_agent_is_started_again_does_not_cut_that_start_off() {
    let w = quiet();
    let id = w.add("Again");
    delegate(&id); settle(&id);
    exits(&w, &id);
    w.script(json!({ "worker": [{ "status": "working" }] }));
    assert!(say(&id, "WORD-ONE").contains("had exited"));
    let me = id.clone();
    during_start(move || { let said = say(&me, "WORD-TWO"); assert!(said.contains("kept"), "{said}"); });
    settle(&id);
    assert_eq!((starts(&w).len(), row(&id).s("state")), (2, "working"));
    once_in_order(&given(&w, &id), &["WORD-ONE", "WORD-TWO"]);
}

#[test]
fn a_dialog_at_the_start_keeps_the_first_prompt_before_the_messages() {
    let w = quiet();
    w.patch(|s| s["dialogs"] = json!({ "claude": 1 }));
    let id = w.add("Dialog");
    delegate(&id);
    say(&id, "WORD-ONE");
    settle(&id);
    let pane = task(&id).at("link").t("pane");
    assert!(prompts(&w, &pane).is_empty());
    sw::herdr::Herdr::new(None).agent_keys(&pane, &["enter"]).unwrap(); // you answer it
    settle(&id);
    once_in_order(&given(&w, &id), &["role: agent", "WORD-ONE"]);
}

#[test]
fn a_start_that_fails_keeps_the_messages_for_the_next_one() {
    let w = quiet();
    w.patch(|s| s["missing"] = json!(["claude"]));
    let id = w.add("Fails");
    delegate(&id);
    say(&id, "WORD-ONE");
    settle(&id);
    assert_eq!(stage(&id), "failed");
    w.patch(|s| s["missing"] = json!([]));
    delegate(&id); settle(&id);
    once_in_order(&given(&w, &id), &["role: agent", "WORD-ONE"]);
}

#[test]
fn a_message_that_starts_a_task_done_several_times_at_once_goes_to_each_attempt() {
    let w = world_with(Opts { repo: true, settings: json!({ "review.when": "never", "attempts.by": 2 }), ..Default::default() });
    w.script(json!({ "worker": [{ "status": "working" }, { "status": "working" }] }));
    let id = w.add("Twice");
    say(&id, "WORD-ONE");
    settle(&id);
    let k = kids(&id);
    assert_eq!(k.len(), 2);
    for c in &k { once_in_order(&given(&w, c.s("id")), &["WORD-ONE"]); }
}

#[test]
fn retry_starts_an_exited_agent_again_in_its_conversation() {
    for noted in [false, true] {
        let w = quiet();
        let id = w.add("Exited");
        delegate(&id); settle(&id);
        saved(&id);
        exits(&w, &id);
        let session = task(&id).t("session");
        assert_eq!(row(&id).s("note"), "The agent has exited");
        w.script(json!({ "worker": [{ "status": "working" }] }));
        // the board's key and the command's, with a note of what to do
        if noted { finish_line::send_error_noted(&id, "WORD-NOTE").unwrap(); } else { finish_line::retry(&id).unwrap(); }
        settle(&id);
        let started: Vec<String> = calls(&w).into_iter().filter(|c| c.starts_with("agent start")).collect();
        assert_eq!(started.len(), 2);
        assert!(started[1].contains(&format!("--resume {session}")), "{}", started[1]);
        assert_eq!((stage(&id).as_str(), row(&id).s("state")), ("working", "working"));
        if noted { once_in_order(&given(&w, &id), &["WORD-NOTE"]); }
    }
}

#[test]
fn retry_starts_an_agent_that_never_came_up_and_refuses_one_at_work() {
    let w = quiet();
    let id = w.add("Stuck");
    delegate(&id); settle(&id);
    assert!(finish_line::retry(&id).unwrap_err().msg.contains("nothing to retry"));
    exits(&w, &id);
    sw::store::tasks::patch(&id, |t| { for k in ["session", "startedAgentAt", "last"] { t.del(k); } }).unwrap(); // as its cut-off start left it
    w.script(json!({ "worker": [{ "status": "working" }] }));
    finish_line::send_error_noted(&id, "").unwrap();
    settle(&id);
    assert_eq!((starts(&w).len(), row(&id).s("state")), (2, "working"));
    once_in_order(&given(&w, &id), &["role: agent"]);
}

#[test]
fn a_message_while_a_task_whose_agent_is_still_there_is_delegated_again_goes_in_with_the_word_to_continue() {
    let w = quiet();
    let id = w.add("Still there");
    delegate(&id); settle(&id);
    talk::stop(&id).unwrap();
    w.script(json!({ "worker": [{ "status": "working" }] }));
    delegate(&id);
    assert!(say(&id, "WORD-ONE").contains("kept"));
    settle(&id);
    assert_eq!((stage(&id).as_str(), starts(&w).len()), ("working", 1));
    once_in_order(&given(&w, &id), &["Continue this task.", "WORD-ONE"]);
}

#[test]
fn a_message_while_an_approved_plans_build_starts_goes_in_with_it() {
    let w = world_with(Opts { repo: true, settings: json!({ "review.when": "never", "plan.approve": "you" }), ..Default::default() });
    unsafe { std::env::set_var("HERDR_PROJECTS_SANDBOX", "bwrap") };
    w.patch(|s| s["pids"] = json!(true)); // its writer's program can be ended
    w.script(json!({ "worker": [{ "plan": "# The plan\n", "note": "Planned." }, { "status": "working" }] }));
    let id = w.add("Planned");
    delegate(&id);
    assert_eq!(settle(&id).s("stage"), "plan");
    finish_line::approve(&id, None, false).unwrap();
    assert_eq!(stage(&id), "starting");
    assert!(say(&id, "WORD-ONE").contains("kept"));
    settle(&id);
    assert_eq!(stage(&id), "working");
    assert!(task(&id).at("plan").b("built"));
    once_in_order(&given(&w, &id), &["WORD-ONE"]);
}

/// The board's own pass, as it comes while a program draws its screen, idle.
fn pass() { sw::housekeeping::housekeeping(&sw::herdr::cli::current_socket(), sw::housekeeping::Force::Yes); }

#[test]
fn a_pass_of_the_board_while_an_exited_agent_is_started_again_hands_nothing_over_before_that_start() {
    for (told, resumes) in [(true, false), (true, true), (false, false), (false, true)] {
        let w = quiet();
        let id = w.add("Passes");
        delegate(&id); settle(&id);
        if resumes { saved(&id); }
        exits(&w, &id);
        w.script(json!({ "worker": [{ "status": "working" }] }));
        if told { say(&id, "WORD-ONE"); } else { finish_line::retry(&id).unwrap(); }
        let (me, pane) = (id.clone(), task(&id).at("link").t("pane"));
        during_start(move || { assert!(say(&me, "WORD-TWO").contains("kept")); pass(); sw::hook::on_pane(&sw::herdr::cli::current_socket(), &pane); });
        settle(&id);
        for _ in 0..3 { pass(); settle(&id); }
        let all = given(&w, &id);
        assert_eq!((starts(&w).len(), prompts(&w, task(&id).at("link").s("pane")).len()), (2, 1), "{told} {resumes}: {all}");
        once_in_order(&all, if told { &["WORD-ONE", "WORD-TWO"] } else { &["WORD-TWO"] });
        assert!(resumes || all.contains("role: agent"), "{all}");
        assert!(sw::store::inbox::pending_text(&id).is_empty());
    }
}

#[test]
fn words_put_back_are_the_ones_that_were_taken_whatever_was_handed_over_since() {
    use sw::store::inbox::{pending_text, queue_text, take_text, take_words, untake_words};
    let w = quiet();
    let id = w.add("Inbox");
    let q = |x: &str, extra: Value| queue_text(&id, x, extra.as_object().cloned().unwrap()).unwrap();
    let left = || pending_text(&id).iter().map(|m| m.t("text")).collect::<Vec<_>>();
    q("one", json!({ "wake": { "reason": "review" } }));
    let one = take_words(&id).unwrap();
    q("two", json!({}));
    let two = take_words(&id).unwrap();
    q("three", json!({}));
    untake_words(&id, &one).unwrap(); // "two" was handed over meanwhile
    assert_eq!(left(), ["one", "three"]);
    assert_eq!(pending_text(&id)[0].at("wake").s("reason"), "review");
    take_text(&id).unwrap();
    // taken in two steps, put back in the other order
    q("four", json!({})); let four = take_words(&id).unwrap();
    q("five", json!({})); let five = take_words(&id).unwrap();
    untake_words(&id, &five).unwrap(); untake_words(&id, &four).unwrap();
    assert_eq!(left(), ["four", "five"]);
    assert_eq!(two, ["two"]);
}
