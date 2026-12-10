//! The `approval` event (autopilot/approval.rs): a task that begins to wait for approval wakes its repo's coordinator at
//! once, once per wait, its autopilot on or off, with what waits in one line. The case of DEMO-127: a risky task, its
//! review passed and its CI green, that waited 7.6 hours for a coordinator's yes.
use crate::autopilot::told::{hello, keep};
use crate::common;
use common::pilot::*;
use common::*;
use serde_json::json;
use sw::json::*;

/// DEMO-127 as it came to wait: risky, its review passed, the checks of its pull request green.
fn waits_like_demo_127(id: &str) {
    sw::store::tasks::set(id, json!({ "stage": "approval", "pr": "https://github.com/o/proj/pull/127", "prState": "passing",
        "review": { "pass": true, "meets": true, "findings": [] },
        "risk": { "class": "risqué", "criteria": [{ "text": "migration de base de données" }] } })).unwrap();
}
fn tag(id: &str) -> String { sw::store::keys::say_id(id, &sw::store::keys::repo_keys()) }
fn about(w: &World, co: &sw::coordinator::co::Co, id: &str) -> Vec<String> { prompts_of(w, co).into_iter().filter(|p| p.contains(&tag(id)) && p.contains("waits for approval")).collect() }

#[test]
fn autopilot_off_a_risky_task_with_its_review_passed_and_ci_green_wakes_its_repo_coordinator_within_the_second_once() {
    let w = pilot_world();
    let co = proj(&w);
    hello(&w, &co); // its coordinator ran once, and is at rest; never on autopilot
    assert!(!record(&co).b("on"));
    let id = w.add("Migrate the invoices");
    keep(&w);
    waits_like_demo_127(&id);
    let began = sw::clock::now();
    sw::clock::advance(1000); // the keeper's next tick, a second on
    keep(&w);
    let woke = about(&w, &co, &id);
    assert_eq!(woke, [format!("Board: {} (Migrate the invoices) waits for approval: review passed, CI green, risky (migration de base de données); Revue du risque : pas faite sur ce commit.", tag(&id))], "{:?}", prompts_of(&w, &co));
    assert!(sw::clock::now() - began < 60_000);
    // Waiting still for the same yes: no second wake, an hour on.
    end_turn(&w, &co);
    for _ in 0..3 { minutes(20); keep(&w); }
    assert_eq!(about(&w, &co, &id).len(), 1);
    // Sent back, then waiting again: a new wait, a new wake.
    sw::store::tasks::set(&id, json!({ "stage": "working" })).unwrap(); keep(&w);
    minutes(1); waits_like_demo_127(&id); keep(&w);
    assert_eq!(about(&w, &co, &id).len(), 2);
}
#[test]
fn the_wake_of_a_risky_task_says_the_verdict_of_its_risk_review_and_the_effort_that_judged_it() {
    let w = pilot_world();
    let co = proj(&w);
    hello(&w, &co);
    let id = w.add("Migrate the invoices");
    keep(&w);
    waits_like_demo_127(&id);
    sw::store::tasks::set(&id, json!({ "reviewedHead": "abc1234", "riskReview": { "head": "abc1234", "meets": true, "effort": "high", "by": "codex", "text": "La migration est réversible.", "findings": [] } })).unwrap();
    sw::clock::advance(1000);
    keep(&w);
    let woke = about(&w, &co, &id);
    assert_eq!(woke, [format!("Board: {} (Migrate the invoices) waits for approval: review passed, CI green, risky (migration de base de données); Revue du risque (effort high, codex) : risques maîtrisés. La migration est réversible.", tag(&id))], "{:?}", prompts_of(&w, &co));
}
#[test]
fn on_autopilot_it_wakes_at_once_inside_the_gap_and_says_it_once_not_also_as_stuck_or_as_news() {
    let w = pilot_world();
    ok(&["set", "approve.coordinator", "yes"]);
    let co = proj(&w);
    ok(&["autopilot", "on", "--project", "proj", "--goal", "Docs", "--autopilot.every", "none", "--autopilot.startAtOnce", "no"]);
    keep(&w); keep(&w); end_turn(&w, &co); keep(&w); // the wake of turning on, answered: the 10 minutes' gap starts now
    let n = prompts_of(&w, &co).len();
    let id = w.add("Migrate the invoices");
    keep(&w);
    assert_eq!(prompts_of(&w, &co).len(), n, "its `added` waits for the gap");
    waits_like_demo_127(&id);
    sw::clock::advance(1000);
    keep(&w);
    let all = prompts_of(&w, &co);
    assert_eq!(all.len(), n + 1, "woken at once, inside the gap: {all:?}");
    assert!(all[n].starts_with("Autopilot: ") && all[n].contains(&format!("{} waits for approval: review passed, CI green, risky (migration de base de données)", tag(&id))), "{all:?}");
    assert!(!all[n].contains("ready to approve"), "not also as stuck: {all:?}");
    end_turn(&w, &co); for _ in 0..3 { minutes(20); keep(&w); }
    assert_eq!(about(&w, &co, &id).len(), 1, "{:?}", prompts_of(&w, &co));
    assert!(!prompts_of(&w, &co).iter().any(|p| p.starts_with("Board") && p.contains(&tag(&id))), "{:?}", prompts_of(&w, &co));
}
#[test]
fn approval_is_in_the_default_events_and_can_be_left_out() {
    let w = pilot_world();
    let co = proj(&w);
    assert_eq!(sw::autopilot::record::words(&co, "autopilot.when"), "done stuck added approval");
    ok(&["set", "autopilot.when", "done stuck", "--project-coordinator", "proj"]);
    hello(&w, &co);
    let id = w.add("Migrate the invoices");
    keep(&w);
    waits_like_demo_127(&id); keep(&w);
    assert!(about(&w, &co, &id).is_empty(), "{:?}", prompts_of(&w, &co));
}
