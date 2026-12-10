//! Under `approve.coordinator yes` a coordinator on autopilot looks after every task of its area on this machine, not
//! only its own (docs/autopilot.md): your task that fails, or waits for a yes after a failed review, wakes it, its
//! retry in that wake is let through, and once the retries are used it wakes it once more (`relances épuisées`).
//! Without that setting nothing changes.
use super::{last_prompt, on_and_quiet};
use crate::common;
use common::pilot::*;
use common::*;
use serde_json::json;
use sw::json::*;

const QUIET: [&str; 8] = ["--autopilot.every", "none", "--autopilot.when", "stuck", "--autopilot.gap", "1m", "--autopilot.startAtOnce", "no"];

#[test]
fn under_approve_coordinator_yes_your_failing_task_wakes_it_and_once_more_when_its_retries_are_used() {
    let w = pilot_world();
    ok(&["set", "approve.coordinator", "yes"]); // yours, in your own shell
    let co = proj(&w);
    on_and_quiet(&w, &co, &QUIET);
    let id = w.add("Yours");
    minutes(2); tick(&w);
    sw::store::tasks::set(&id, json!({ "stage": "failed" })).unwrap();
    minutes(2); tick(&w);
    assert_eq!(last_prompt(&w, &co), format!("Autopilot: {} is stuck", short(&id)));
    let n = prompts_of(&w, &co).len();
    minutes(2); tick(&w); tick(&w);
    assert_eq!(prompts_of(&w, &co).len(), n, "not again while it stays so");
    // its retry used: failing again wakes it once more, said so, and then no more
    sw::autopilot::record::change(&co, |ap, _| { sw::autopilot::all::count_retry(ap, &id); true }).unwrap();
    assert!(sw::autopilot::record::task_rec(&record(&co), &id).is_none(), "your task is not counted as its own");
    sw::store::tasks::set(&id, json!({ "stage": "working" })).unwrap(); minutes(2); tick(&w);
    sw::store::tasks::set(&id, json!({ "stage": "failed" })).unwrap(); minutes(2); tick(&w);
    assert_eq!(last_prompt(&w, &co), format!("Autopilot: {} is stuck (relances épuisées)", short(&id)));
    let n = prompts_of(&w, &co).len();
    sw::store::tasks::set(&id, json!({ "stage": "working" })).unwrap(); minutes(2); tick(&w);
    sw::store::tasks::set(&id, json!({ "stage": "failed" })).unwrap(); minutes(2); tick(&w); tick(&w);
    assert_eq!(prompts_of(&w, &co).len(), n, "once");
    assert!(sw::autopilot::care::needing(&co, &record(&co), &sw::autopilot::limits::board_tasks(), false).iter().any(|(t, _)| *t == id));
}

#[test]
fn under_approve_coordinator_yes_your_task_waiting_for_a_yes_after_a_failed_review_wakes_it() {
    let w = pilot_world();
    ok(&["set", "approve.coordinator", "yes"]);
    let co = proj(&w);
    on_and_quiet(&w, &co, &QUIET);
    let (failed, ready) = (w.add("Reviewed"), w.add("Ready"));
    minutes(2); tick(&w);
    sw::store::tasks::set(&failed, json!({ "stage": "approval", "review": { "recommend": false } })).unwrap();
    assert!(sw::status_words::review_failed(&task(&failed)));
    minutes(2); tick(&w);
    assert_eq!(last_prompt(&w, &co), format!("Autopilot: {} is stuck", short(&failed)));
    // a plain merge's yes too, risky or not, under autopilot.approve no
    sw::store::tasks::set(&ready, json!({ "stage": "approval", "risk": { "class": "risqué" } })).unwrap();
    minutes(2); tick(&w); minutes(2); tick(&w); // the gap after its last turn
    assert_eq!(last_prompt(&w, &co), format!("Autopilot: {} is ready to approve", short(&ready)));
}

#[test]
fn without_approve_coordinator_your_tasks_wake_nothing_and_stay_out_of_its_reach() {
    let w = pilot_world();
    let co = proj(&w);
    on_and_quiet(&w, &co, &QUIET);
    let (failed, ready) = (w.add("Yours"), w.add("Ready"));
    minutes(2); tick(&w);
    sw::store::tasks::set(&failed, json!({ "stage": "failed" })).unwrap();
    sw::store::tasks::set(&ready, json!({ "stage": "approval", "review": { "recommend": false } })).unwrap();
    minutes(2); tick(&w); tick(&w);
    assert_eq!(prompts_of(&w, &co).len(), 1, "{:?}", prompts_of(&w, &co));
    let shown = ok(&["autopilot", "show", "--project", "proj"]);
    assert!(shown.contains("May touch: only its own tasks"), "{shown}");
}

#[test]
fn in_its_wake_the_retry_of_your_failed_task_goes_through_under_approve_coordinator_yes_only() {
    let w = pilot_world();
    let mut sc = w.fake.script.borrow().clone(); sc["worker"] = json!([step(1), step(2)]); w.script(sc);
    let id = w.add("Yours");
    ok(&["delegate", &id]);
    assert_eq!(settle(&id).s("stage"), "approval");
    sw::store::tasks::set(&id, json!({ "stage": "failed", "failure": { "title": "The check failed", "detail": "boom" } })).unwrap();
    let co = crate::autopilot_turn::in_wake(&w, &["--autopilot.startAtOnce", "no", "--autopilot.retries", "1"]);
    assert!(refused(&["retry", &id]).contains("It may only retry tasks it may look after"));
    assert!(refused(&["review", &id]).contains("approve.coordinator yes would allow it"));
    in_pane(&w, "");
    ok(&["set", "approve.coordinator", "yes"]);
    let shown = ok(&["autopilot", "show", "--project", "proj"]);
    assert!(shown.contains("looks after every task of its area on this machine"), "{shown}");
    in_pane(&w, &pane_of(&co));
    ok(&["retry", &id, "Look at the check first."]);
    assert_eq!(sw::autopilot::all::retries(&record(&co), &id), 1);
    assert!(sw::autopilot::record::task_rec(&record(&co), &id).is_none());
    sw::store::tasks::set(&id, json!({ "stage": "failed" })).unwrap();
    assert!(refused(&["retry", &id]).contains("Its retries of that task are used"));
    in_pane(&w, "");
}
