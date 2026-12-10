//! The subscription's weekly limit ("You've hit your weekly limit · resets 10pm (Europe/Paris)", as recorded): one
//! notification for all the tasks it stopped, with when it resets, once for each reset.
use super::usage::{on_11_11, WEEKLY};
use crate::common;
use common::*;
use serde_json::json;
use sw::json::*;

const MIN: i64 = 60_000;
fn told_world(how: &str) -> World {
    let w = world_with(Opts { repo: true, settings: json!({ "board.notify": how }), ..Default::default() });
    sw::clock::set(Some(on_11_11(15, 56)));
    w
}
/// A task that stops on this recorded ending.
fn stops(w: &World, name: &str, ends: &str) -> String {
    w.script(json!({ "worker": [{ "files": { format!("{name}.txt"): "half\n" }, "commit": "half the work", "ends": ends }] }));
    let id = w.add(name);
    delegate(&id);
    settle(&id);
    id
}
/// The keeper's look at `at`, and the events `board.notify`'s command was run for: each one's environment.
fn look(w: &World, at: i64) -> Vec<Vec<String>> {
    sw::clock::set(Some(at));
    sw::keeper::tick_once(&w.socket, false);
    let out = std::cell::RefCell::new(vec![]);
    sw::runner::drain_jobs(&|job, _, extra| if job == "notify" { out.borrow_mut().push(extra.to_vec()) });
    out.into_inner()
}
fn line(reset: &str, ids: &[&String]) -> Vec<Vec<String>> {
    let keys = sw::store::keys::repo_keys();
    let ids: Vec<String> = ids.iter().map(|id| sw::store::keys::say_id(id, &keys)).collect();
    vec![vec!["HERDR_PROJECTS_ID=".into(), format!("HERDR_PROJECTS_TITLE=quota hebdomadaire Claude atteint, reset le {reset} (Paris) ; tâches arrêtées : {}", ids.join(", ")), "HERDR_PROJECTS_EVENT=quota atteint".into()]]
}

#[test]
fn three_tasks_the_weekly_limit_stopped_are_one_notification_with_its_reset_and_the_three_of_them() {
    let w = told_world("tell-me");
    let start = sw::clock::now();
    let mut ids = vec![];
    for n in 0..3 {
        let at = start + n * MIN;
        sw::clock::set(Some(at));
        ids.push(stops(&w, &format!("Stopped {n}"), WEEKLY));
        assert!(look(&w, at).is_empty(), "not one by one");
    }
    assert_eq!(look(&w, start + 5 * MIN), line("11/11 22:00", &[&ids[0], &ids[1], &ids[2]]));
    for m in [5, 6, 60, 360] { assert!(look(&w, start + m * MIN).is_empty(), "once: {m}"); }
    // A fourth on the same limit: the same reset, told already.
    sw::clock::set(Some(start + 361 * MIN));
    stops(&w, "Later", WEEKLY);
    assert!(look(&w, start + 361 * MIN).is_empty() && on_11_11(22, 0) > start + 361 * MIN);
}

#[test]
fn a_task_that_hits_it_again_after_the_reset_is_told_with_the_new_reset() {
    let w = told_world("tell-me");
    let a = stops(&w, "One", WEEKLY);
    let b = stops(&w, "Two", WEEKLY);
    assert_eq!(look(&w, on_11_11(16, 30)), line("11/11 22:00", &[&a, &b]));
    // The board carries the first on, and it stops again: the next 10pm.
    w.script(json!({ "worker": [{ "ends": WEEKLY }] }));
    assert!(look(&w, on_11_11(22, 2)).is_empty());
    settle(&a);
    assert_eq!(sw::limits::usage::of(&task(&a)).unwrap().resets_at, Some(on_11_11(22, 0) + 1440 * MIN));
    assert_eq!(look(&w, on_11_11(22, 30)), line("12/11 22:00", &[&a]));
    assert!(look(&w, on_11_11(22, 31)).is_empty());
}

#[test]
fn a_session_limit_is_not_told() {
    let w = told_world("tell-me");
    stops(&w, "Session", "claude-usage-limit-made");
    assert!(look(&w, on_11_11(16, 30)).is_empty());
}

#[test]
fn with_no_command_nothing_runs_and_the_bell_rings_once_on_an_open_board() {
    use sw::board::update::{update, Effect, Event};
    let w = told_world("bell");
    stops(&w, "One", WEEKLY);
    let mut b = common::board::open(&w.root, 40);
    let mut rings = || { let d = sw::board::data::load(&sw::board::data::Wants { cwd: w.root.display().to_string(), ..Default::default() }); update(&mut b.s, Event::Loaded(Box::new(d))).iter().filter(|e| matches!(e, Effect::Bell)).count() };
    assert_eq!(rings(), 0);
    assert!(look(&w, on_11_11(16, 30)).is_empty());
    assert_eq!((rings(), rings()), (1, 0));
}

#[test]
fn a_weekly_limit_goes_to_no_fallback_agent_the_three_wait_for_the_reset_and_a_session_limit_still_does() {
    let w = cut_world("30", json!({ "board.notify": "tell-me", "worker.fallback": "codex" }));
    sw::clock::set(Some(on_11_11(15, 56)));
    let ids: Vec<String> = (0..3).map(|n| stops(&w, &format!("Stopped {n}"), WEEKLY)).collect();
    assert_eq!(look(&w, on_11_11(16, 30)), line("11/11 22:00", &[&ids[0], &ids[1], &ids[2]]));
    for id in &ids { assert_eq!((task(id).t("agent"), task(id).t("stage"), task(id).arr("handovers").len()), ("claude".into(), "failed".into(), 0)); }
    // After the reset: carried on by the board, the oldest first, on the program it was on.
    w.script(json!({ "worker": [{ "status": "working" }] }));
    look(&w, on_11_11(22, 2));
    settle(&ids[0]);
    assert_eq!(ids.iter().map(|id| (task(id).t("agent"), task(id).t("stage"))).collect::<Vec<_>>(), [("claude".to_string(), "working".to_string()), ("claude".into(), "failed".into()), ("claude".into(), "failed".into())]);
    w.script(json!({ "worker": [{ "ends": "claude-usage-limit-made" }, { "status": "working" }] }));
    let other = w.add("Session");
    delegate(&other);
    settle(&other);
    assert_eq!(task(&other).s("agent"), "codex");
}

const SAID: &str = "You've hit your weekly limit · resets 10pm (Europe/Paris)";
fn fail(id: &str, msg: &str, at: i64) { sw::store::tasks::set(id, json!({ "stage": "failed", "agent": "claude", "msg": msg, "failure": { "stage": "agent", "detail": msg, "at": at } })).unwrap(); }

#[test]
fn two_resets_found_in_one_look_are_two_lines_each_with_its_own_tasks_once() {
    let w = told_world("tell-me");
    let (a, b, c) = (w.add("One"), w.add("Two"), w.add("Three"));
    fail(&a, SAID, on_11_11(15, 56));
    fail(&b, "You've hit your weekly limit · resets Nov 18, 10pm (Europe/Paris)", on_11_11(15, 57));
    fail(&c, SAID, on_11_11(15, 58));
    let told = look(&w, on_11_11(16, 30));
    assert_eq!(told, [line("11/11 22:00", &[&a, &c]), line("18/11 22:00", &[&b])].concat());
    assert!(look(&w, on_11_11(16, 31)).is_empty());
}

#[test]
fn a_stop_whose_reset_is_not_said_or_cannot_be_read_sends_nothing_and_changes_no_other_line() {
    for said in ["", " · resets …", " · resets 5", " · resets 10pm (Mars/Olympus_Mons)"] {
        let w = told_world("tell-me");
        let (a, b) = (w.add("One"), w.add("Two"));
        fail(&a, &format!("You've hit your weekly limit{said}"), on_11_11(15, 56));
        assert!(look(&w, on_11_11(16, 30)).is_empty(), "{said}");
        assert_eq!(sw::shown::states::group_of(&sw::shown::states::as_row(&row(&a))), sw::shown::states::LIMITED, "on the board");
        fail(&b, SAID, on_11_11(16, 40));
        assert_eq!(look(&w, on_11_11(16, 50)), line("11/11 22:00", &[&b]));
        fail(&a, &format!("You've hit your weekly limit{said}"), on_11_11(17, 0));
        assert!(look(&w, on_11_11(17, 30)).is_empty());
    }
}

#[test]
fn a_reset_nearer_than_the_wait_is_told_at_it() {
    let w = told_world("tell-me");
    let a = w.add("One");
    fail(&a, SAID, on_11_11(21, 58));
    assert!(look(&w, on_11_11(21, 59)).is_empty());
    assert_eq!(look(&w, on_11_11(22, 0)), line("11/11 22:00", &[&a]));
}
