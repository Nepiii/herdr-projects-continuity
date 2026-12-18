//! A task that stays stuck wakes its coordinator once for each state (autopilot/stuck_once.rs). DEMO-184 (16/12/2026):
//! its agent's program ended before it took its instructions; the board told it again every few minutes, it failed the
//! same way each time, and each time woke the coordinator, 71 times, answered `still stuck, I leave it`. Replayed here:
//! one wake for that state, none after an answer with nothing done (its row says it is the human's, or, one only
//! the human may unblock, `board.notify` hears of it once), and a new state or someone acting on it wakes it again.
use super::{last_prompt, on_and_quiet};
use crate::common;
use common::pilot::*;
use common::*;
use serde_json::json;
use sw::coordinator::co::Co;
use sw::json::*;

const QUIET: [&str; 8] = ["--autopilot.every", "none", "--autopilot.when", "stuck", "--autopilot.gap", "1m", "--autopilot.startAtOnce", "no"];
const NOT_STARTED: &str = "The agent has not started on its instructions";

/// Not started: its program ended before it took the text (DEMO-184's failure, at `at`).
fn not_started(id: &str, title: &str) {
    sw::store::tasks::set(id, json!({ "stage": "failed", "msg": "Not started: its instructions sit unsent in its box",
        "failure": { "stage": "send", "title": title, "detail": format!("The board typed the text into the agent's box at {}.", sw::clock::now()), "at": sw::clock::now() } })).unwrap();
}
/// The board tells it again (silent/agent.rs): its program starts, and ends before it takes the text.
fn told_again(w: &World, id: &str) {
    sw::store::tasks::set(id, json!({ "stage": "working", "msg": "", "failure": null })).unwrap();
    minutes(1); tick(w);
    not_started(id, NOT_STARTED);
    minutes(14); tick(w); tick(w);
}
/// Yours, failed as DEMO-184 did, under `approve.coordinator yes`: it wakes it once (`is stuck`).
fn demo_184(w: &World, retries: &str) -> (Co, String) {
    ok(&["set", "approve.coordinator", "yes"]);
    let co = proj(w);
    let mut a = QUIET.to_vec(); a.extend_from_slice(&["--autopilot.retries", retries]);
    on_and_quiet(w, &co, &a);
    let id = w.add("Migration of a read right");
    minutes(2); tick(w);
    not_started(&id, NOT_STARTED);
    minutes(2); tick(w); tick(w);
    assert_eq!(last_prompt(w, &co), format!("Autopilot: {} is stuck", short(&id)));
    (co, id)
}

#[test]
fn demo_184_told_again_and_failing_the_same_way_wakes_it_once_and_its_status_line_says_it_is_yours() {
    let w = pilot_world();
    let (co, id) = demo_184(&w, "2");
    let n = prompts_of(&w, &co).len();
    // A day of the board telling it again, every 15 minutes, failing the same way: no wake.
    for _ in 0..96 { told_again(&w, &id); }
    assert_eq!(prompts_of(&w, &co).len(), n, "{:?}", prompts_of(&w, &co));
    // Its wake was answered with nothing done on the board: its row says it is yours, beside its own words.
    let t = task(&id);
    assert!(t.s("msg").starts_with("Not started"), "{}", t.s("msg"));
    assert!(sw::shown::row_says::sentence(&t).text().ends_with(&sw::autopilot::stuck_once::left_words(&co)), "{}", sw::shown::row_says::sentence(&t).text());
}

#[test]
fn a_new_error_wakes_it_again_and_so_does_someone_acting_on_it() {
    let w = pilot_world();
    let (co, id) = demo_184(&w, "2");
    told_again(&w, &id);
    let n = prompts_of(&w, &co).len();
    // Another error: a new state.
    sw::store::tasks::set(&id, json!({ "stage": "working", "msg": "", "failure": null })).unwrap(); minutes(1); tick(&w);
    not_started(&id, "The agent's program could not start");
    minutes(11); tick(&w); tick(&w);
    assert_eq!(prompts_of(&w, &co).len(), n + 1);
    assert_eq!(last_prompt(&w, &co), format!("Autopilot: {} is stuck", short(&id)));
    // Someone acts on it (a command of yours on it), and it fails the same way again: a new state too.
    in_pane(&w, "");
    let said = cli(&["retry", &id]).map(|r| r.1).unwrap_or_else(|e| e.msg);
    assert!(sw::autopilot::stuck_once::acted_at(&id) > 0, "the command marks it acted on: {said}");
    told_again(&w, &id);
    assert_eq!(prompts_of(&w, &co).len(), n + 2, "{:?}", prompts_of(&w, &co));
}

#[test]
fn a_wake_its_coordinator_acted_on_leaves_nothing_to_you_and_its_next_failure_wakes_it_again() {
    let w = pilot_world();
    ok(&["set", "approve.coordinator", "yes"]);
    let co = proj(&w);
    let mut a = QUIET.to_vec(); a.extend_from_slice(&["--autopilot.retries", "2"]);
    on_and_quiet(&w, &co, &a);
    let id = w.add("Yours");
    minutes(2); tick(&w);
    not_started(&id, NOT_STARTED);
    minutes(2);
    // Typed in, and, in that turn, a command of its own on the task, before the board sees the turn end.
    tick(&w);
    assert_eq!(last_prompt(&w, &co), format!("Autopilot: {} is stuck", short(&id)));
    minutes(1);
    sw::autopilot::stuck_once::acted(&id);
    tick(&w); tick(&w);
    assert!(!sw::shown::row_says::sentence(&task(&id)).text().contains("did nothing"));
    let n = prompts_of(&w, &co).len();
    told_again(&w, &id);
    assert_eq!(prompts_of(&w, &co).len(), n + 1, "it acted: the same failure after that is a new one");
}

#[test]
fn one_only_you_may_unblock_answered_with_nothing_done_is_told_to_board_notify_once() {
    let w = pilot_world();
    ok(&["set", "board.notify", "notify-me"]);
    let (co, id) = demo_184(&w, "1");
    // Its retry used (autopilot.retries 1), it fails again: the wake says so, and the task is yours now.
    sw::autopilot::record::change(&co, |ap, _| { sw::autopilot::all::count_retry(ap, &id); true }).unwrap();
    sw::autopilot::stuck_once::acted(&id); // as its retry command does
    sw::store::tasks::set(&id, json!({ "stage": "working", "msg": "", "failure": null })).unwrap(); minutes(11); tick(&w);
    not_started(&id, NOT_STARTED);
    tick(&w);
    assert_eq!(last_prompt(&w, &co), format!("Autopilot: {} is stuck (relances épuisées)", short(&id)));
    let told = || {
        let ran = std::cell::RefCell::new(vec![]);
        sw::autopilot::tick::autopilot_tick(&w.socket, sw::clock::now());
        sw::runner::drain_jobs(&|job, _, env| if job == "notify" && env.iter().any(|e| e == &format!("HERDR_PROJECTS_EVENT={}", sw::autopilot::stuck_once::EVENT)) { ran.borrow_mut().push(env.to_vec()); });
        ran.into_inner()
    };
    minutes(1);
    let first = told();
    assert_eq!(first.len(), 1, "{first:?}");
    let title = first[0].iter().find_map(|x| x.strip_prefix("HERDR_PROJECTS_TITLE=")).unwrap_or("").to_string();
    assert!(title.contains("Migration of a read right") && title.contains(NOT_STARTED), "{title}");
    assert_eq!(first[0].iter().find_map(|x| x.strip_prefix("HERDR_PROJECTS_ID=")), Some(id.as_str()));
    // Not again, however long it stays so; and its status line is left as it is.
    let n = prompts_of(&w, &co).len();
    for _ in 0..8 { told_again(&w, &id); minutes(1); assert!(told().is_empty()); }
    assert_eq!(prompts_of(&w, &co).len(), n);
    assert!(!sw::shown::row_says::sentence(&task(&id)).text().contains("did nothing"));
}

#[test]
fn a_question_left_to_you_keeps_its_decision_on_the_board_and_its_row_says_it_is_yours() {
    let w = pilot_world();
    ok(&["set", "approve.coordinator", "yes"]);
    let co = proj(&w);
    let mut a = QUIET.to_vec(); a.extend_from_slice(&["--autopilot.retries", "2"]);
    on_and_quiet(&w, &co, &a);
    let id = w.add("Yours");
    minutes(2); tick(&w);
    let q = "Which draft should I use?";
    sw::store::tasks::set(&id, json!({ "stage": "asks", "kind": "question", "msg": q, "question": { "text": q, "msg": q, "motif": "regle-metier", "pourquoi": ["Both are ready."] }, "suggest": { "text": "The second one.", "msg": q } })).unwrap();
    minutes(2); tick(&w);
    assert_eq!(last_prompt(&w, &co), format!("Autopilot: {} has a question", short(&id)));
    // Its turn ends with nothing done on the task.
    minutes(1); tick(&w); tick(&w);
    let t = task(&id);
    assert_eq!(t.s("msg"), q, "its words stay its question's");
    assert!(sw::actions::blocked::active(&t).is_some(), "its decision still shows");
    let said = sw::shown::row_says::sentence(&t).text();
    assert!(said.contains(&sw::autopilot::stuck_once::left_words(&co)), "{said}");
    // Someone acts on it: its row no longer says so.
    sw::autopilot::stuck_once::acted(&id);
    assert!(!sw::shown::row_says::sentence(&task(&id)).text().contains("did nothing"));
}
