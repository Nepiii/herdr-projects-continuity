//! Under `approve.coordinator yes`, the edges of a coordinator's reach (docs/autopilot.md): never a task of another
//! repo, also at the review limit; a task blocked for an access wakes it; a task another coordinator's autopilot owns
//! wakes that one alone while it is on, and the nearest once it is off; a retry that fails again before the board looks
//! still wakes it, `relances épuisées`; and its retry of a task whose review failed sends the review back.
use super::{last_prompt, on_and_quiet};
use crate::common;
use common::pilot::*;
use common::*;
use serde_json::json;
use sw::coordinator::co::Co;
use sw::json::*;

const QUIET: [&str; 8] = ["--autopilot.every", "none", "--autopilot.when", "stuck", "--autopilot.gap", "1m", "--autopilot.startAtOnce", "no"];
fn yes() { in_pane_none(); ok(&["set", "approve.coordinator", "yes"]); }
fn in_pane_none() { unsafe { std::env::remove_var("HERDR_PANE_ID"); } }
fn reasons(co: &Co) -> Vec<String> {
    let ap = record(co);
    let mut all: Vec<String> = ap.arr("pending").iter().map(|r| r.t("task")).collect();
    all.extend(ap.arr("wakes").iter().map(|r| r.t("why")));
    all
}

#[test]
fn at_the_review_limit_a_task_of_another_repo_stays_out_of_its_wake() {
    let w = pilot_world();
    yes();
    let other = w.base.join("other"); std::fs::create_dir_all(&other).unwrap(); git(&other, &["init", "-q", "-b", "main"]); sw::store::repos::repo_of(&other).unwrap();
    let far = sw::actions::filing::add(&other, "Elsewhere", Default::default()).unwrap().t("id");
    sw::store::tasks::set(&far, json!({ "stage": "failed", "failure": { "title": "x" }, "blocked": { "motif": "limite-revue", "msg": "Stopped" } })).unwrap();
    assert!(sw::finish::review_limit::stopped(&task(&far)));
    crate::autopilot_turn::in_wake(&w, &["--autopilot.startAtOnce", "no"]);
    for cmd in ["tell", "retry", "review", "fix"] {
        let e = refused(&[cmd, &far, "Go on."]);
        assert!(e.contains("Refused in an autopilot wake"), "{cmd}: {e}");
    }
    assert_eq!(task(&far).s("stage"), "failed");
    in_pane(&w, "");
}

#[test]
fn a_task_blocked_for_an_access_wakes_it() {
    let w = pilot_world();
    yes();
    let co = proj(&w);
    on_and_quiet(&w, &co, &QUIET);
    let id = w.add("Yours");
    minutes(2); tick(&w);
    sw::store::tasks::set(&id, json!({ "stage": "asks", "kind": "auth", "blocked": { "motif": "acces", "msg": "Needs a token" } })).unwrap();
    minutes(2); tick(&w);
    assert!(last_prompt(&w, &co).starts_with(&format!("Autopilot: {} is blocked", short(&id))), "{}", last_prompt(&w, &co));
    // a permission prompt stays the human's
    let p = w.add("Asks leave");
    sw::store::tasks::set(&p, json!({ "stage": "asks", "kind": "permission" })).unwrap();
    minutes(2); tick(&w); minutes(2); tick(&w);
    assert!(!reasons(&co).iter().any(|r| r.contains(&short(&p)) || *r == p));
}

#[test]
fn another_coordinators_autopilot_task_wakes_that_one_alone_and_the_nearest_once_that_one_is_off() {
    let w = pilot_world();
    yes();
    let (co, mach) = (proj(&w), Co::machine(&w.socket));
    on_and_quiet(&w, &co, &QUIET);
    ok(&["autopilot", "on", "--machine", "--goal", "Docs", "--autopilot.every", "none", "--autopilot.when", "stuck", "--autopilot.gap", "1m", "--autopilot.startAtOnce", "no"]);
    tick(&w); tick(&w);
    let added = sw::autopilot::add::add(&mach, &w.root, "The machine's", Default::default(), &[], false).unwrap().task.t("id");
    let started = w.add("Yours, started by the machine's");
    sw::autopilot::record::change(&mach, |ap, _| { sw::autopilot::record::own_task(ap, &started, "started", sw::clock::now()); true }).unwrap();
    minutes(2); tick(&w);
    for id in [&added, &started] { sw::store::tasks::set(id, json!({ "stage": "failed" })).unwrap(); }
    minutes(2); tick(&w); minutes(2); tick(&w);
    let said = |c: &Co, id: &str| reasons(c).iter().any(|r| r == id || r.contains(&short(id)));
    for id in [&added, &started] { assert!(said(&mach, id), "the machine's: {:?}", record(&mach)); assert!(!said(&co, id), "not the repo's too: {:?}", record(&co)); }
    // the machine's turned off: its task in this repo is the repo's to look after
    in_pane(&w, "");
    ok(&["autopilot", "off", "--machine"]);
    sw::store::tasks::set(&added, json!({ "stage": "working" })).unwrap(); minutes(2); tick(&w);
    sw::store::tasks::set(&added, json!({ "stage": "failed" })).unwrap(); minutes(2); tick(&w); minutes(2); tick(&w);
    assert!(said(&co, &added), "{:?}", record(&co));
    assert!(sw::autopilot::care::needing(&co, &record(&co), &sw::autopilot::limits::board_tasks(), false).iter().any(|(t, _)| *t == added));
}

#[test]
fn its_last_retry_failing_again_before_the_board_looks_still_wakes_it_once_more() {
    let w = pilot_world();
    yes();
    let co = proj(&w);
    on_and_quiet(&w, &co, &[&QUIET[..], &["--autopilot.retries", "1"]].concat());
    let id = w.add("Yours");
    minutes(2); tick(&w);
    sw::store::tasks::set(&id, json!({ "stage": "failed" })).unwrap();
    minutes(2); tick(&w);
    assert_eq!(last_prompt(&w, &co), format!("Autopilot: {} is stuck", short(&id)));
    // its retry, as its wake's command notes it; the task works and fails again between two looks
    sw::autopilot::allow::note(&co, "retry", &["retry".to_string(), id.clone()]);
    sw::store::tasks::set(&id, json!({ "stage": "working" })).unwrap();
    sw::store::tasks::set(&id, json!({ "stage": "failed" })).unwrap();
    minutes(2); tick(&w); minutes(2); tick(&w);
    assert_eq!(last_prompt(&w, &co), format!("Autopilot: {} is stuck (relances épuisées)", short(&id)));
    assert!(sw::autopilot::all::spent(&record(&co), &id));
}

#[test]
fn its_retry_of_your_task_whose_review_failed_sends_the_review_back() {
    let w = pilot_world();
    yes();
    let mut sc = w.fake.script.borrow().clone(); sc["worker"] = json!([step(1), step(2)]); w.script(sc);
    let id = w.add("Yours");
    ok(&["delegate", &id]);
    assert_eq!(settle(&id).s("stage"), "approval");
    let head = task(&id).at("reviewedHead").clone();
    sw::store::tasks::set(&id, json!({ "review": { "score": 2, "recommend": false, "text": "Fix the index.", "head": head } })).unwrap();
    assert!(sw::status_words::review_failed(&task(&id)), "{:?}", task(&id).at("review"));
    let co = crate::autopilot_turn::in_wake(&w, &["--autopilot.startAtOnce", "no"]);
    let said = ok(&["retry", &id]);
    assert!(said.contains("review sent to the agent"), "{said}");
    assert_eq!(sw::autopilot::all::retries(&record(&co), &id), 1);
    in_pane(&w, "");
}
