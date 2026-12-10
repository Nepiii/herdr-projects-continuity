//! The review limit (`limite-revue`): three rounds, the fallback agent once, three rounds of its own, then the task waits
//! for the human under the motif only the board sets; their `retry` starts it again with its counts at 0.
use super::total::{major, pass, settled, still, work};
use crate::common;
use common::pilot::{in_pane, ok, refused};
use common::*;
use serde_json::{json, Value};
use sw::json::*;
use sw::store::reviews::review_history;

pub(super) fn limits(check: bool) -> World {
    let repo_settings = check.then(|| json!({ "check.command": "test -f good.txt" }));
    let w = world_with(Opts { repo: true, settings: json!({ "worker.fallback": "codex", "review.rounds": 3, "review.total": 7 }), repo_settings, origin: true, ..Default::default() });
    for (k, v) in [("HERDR_PROJECTS_RETRY_MS", "30"), ("HERDR_PROJECTS_ENDED_MS", "0"), ("HERDR_PROJECTS_QUIET_MS", "60")] { unsafe { std::env::set_var(k, v) } }
    w.patch(|s| s["pids"] = json!(true));
    w
}
fn failing(n: usize, id: &str) -> Vec<Value> { (0..n).map(|i| if i == 0 { major("Wrong number") } else { still(id, "Still wrong") }).collect() }
/// The same where the fallback takes over after `first` of them: its first review is a full one, with a new finding.
fn failing_twice(first: usize) -> Vec<Value> { [failing(first, "F1"), failing(9 - first, "F2")].concat() }
/// TCK-0001: 9 reviews that all fail. Stopped after the 8th, at the limit.
pub(super) fn tck_0001(w: &World) -> String {
    w.script(json!({ "worker": (1..=9).map(|n| work(n, true)).collect::<Vec<_>>(), "reviewer": failing_twice(4) }));
    let id = w.add("TCK-0001");
    delegate(&id);
    settled(&id, "approval");
    id
}
pub(super) fn motif(id: &str) -> String { task(id).at("blocked").t("motif") }
const REACHED: &str = "7 automatic rounds reached: 6 review, 1 fallback agent (review.total). Approve to merge? Review: Fail";

#[test]
fn nine_failing_reviews_stop_under_limite_revue_after_three_rounds_the_fallback_and_three_rounds() {
    let w = limits(false);
    let id = tck_0001(&w);
    let t = task(&id);
    assert_eq!((t.s("stage"), starts(&w), review_history(&t).len()), ("approval", vec!["claude".to_string(), "codex".into()], 8), "{}", t.s("msg"));
    assert_eq!(motif(&id), "limite-revue");
    assert!(t.s("msg").starts_with(REACHED), "{}", t.s("msg"));
    assert_eq!(sw::notify::event_of(&t), "needs you");
    // a narrow terminal (its columns): the rounds by reason are read, on up to three lines
    for cols in [120, 60, 40] {
        let lines = common::board::open(&w.root, 40).screen(cols);
        assert!(lines.iter().all(|l| l.chars().count() <= cols), "{cols}: {lines:#?}");
        let row = lines.join(" ").split_whitespace().filter(|x| *x != "▌" && *x != "│").collect::<Vec<_>>().join(" ");
        assert!(row.contains("7 automatic rounds reached: 6 review, 1 fallback agent"), "{cols}: {lines:#?}");
    }
    let given = prompts(&w, t.at("link").s("pane"));
    let over = given.iter().find(|p| p.contains("You are taking this task over")).unwrap_or_else(|| panic!("{given:?}"));
    assert!(over.contains("Still wrong") && over.contains("Its pull request: ") && over.contains("Prémisse"), "{over}");
}

#[test]
fn three_failed_checks_and_four_failed_reviews_stop_at_seven_before_the_fallback() {
    let w = limits(true);
    w.script(json!({ "worker": (1..=9).map(|n| work(n, n > 3)).collect::<Vec<_>>(), "reviewer": failing(9, "F1") }));
    let id = w.add("Mixed");
    delegate(&id);
    let t = settled(&id, "approval");
    assert_eq!((t.s("stage"), starts(&w), review_history(&t).len()), ("approval", vec!["claude".to_string()], 4), "{}", t.at("failure"));
    assert_eq!((motif(&id).as_str(), sw::finish::rounds::spent(&t)), ("limite-revue", 7));
    assert!(t.s("msg").starts_with("7 automatic rounds reached: 3 failed check, 4 review (review.total)."), "{}", t.s("msg"));
}

#[test]
fn the_fallbacks_own_rounds_used_up_stop_under_the_motif_below_review_total() {
    let w = cut_world("30", json!({ "worker.fallback": "codex", "review.rounds": 1, "review.total": 50 }));
    w.script(json!({ "worker": (1..=9).map(|n| work(n, true)).collect::<Vec<_>>(), "reviewer": failing_twice(2) }));
    let id = w.add("Used up");
    delegate(&id);
    let t = settled(&id, "approval");
    assert_eq!((motif(&id).as_str(), starts(&w).len(), review_history(&t).len()), ("limite-revue", 2, 4));
    assert!(t.s("msg").starts_with("3 automatic rounds reached: 2 review, 1 fallback agent (review.rounds). Approve to merge?"), "{}", t.s("msg"));
}

#[test]
fn a_failed_check_at_the_cap_stops_under_the_motif_too_and_the_humans_retry_goes_back_to_the_agent() {
    let w = limits(true);
    w.script(json!({ "worker": (1..=30).map(|n| work(n, n > 8)).collect::<Vec<_>>(), "reviewer": [pass()] }));
    let id = w.add("Red");
    delegate(&id);
    let t = settled(&id, "failed");
    assert_eq!((t.s("stage"), motif(&id).as_str(), starts(&w).len()), ("failed", "limite-revue", 2));
    assert!(t.s("msg").starts_with("7 automatic rounds reached: 6 failed check, 1 fallback agent (review.total)."), "{}", t.s("msg"));
    assert_eq!(sw::notify::event_of(&t), "needs you");
    ok(&["retry", &id]);
    let t = settled(&id, "approval");
    assert_eq!((t.s("stage"), motif(&id).as_str(), t.i("checkFails"), sw::finish::rounds::spent(&t)), ("approval", "", 0, 0), "{}", t.at("failure"));
}

#[test]
fn a_research_task_at_the_cap_stops_under_the_motif() {
    let w = world_with(Opts { repo: true, settings: json!({ "review.total": 0, "review.when": "never" }), ..Default::default() });
    w.script(json!({ "worker": [work(1, true)] }));
    let id = sw::actions::filing::add(&w.root, "Research", sw::actions::filing::AddOpts { settings: vec![("research.only".into(), json!(true))], ..Default::default() }).unwrap().t("id");
    delegate(&id);
    let t = settled(&id, "failed");
    assert_eq!((t.s("stage"), motif(&id).as_str()), ("failed", "limite-revue"), "{}", t.s("msg"));
    assert!(t.s("msg").starts_with("review.total is 0"), "{}", t.s("msg"));
}

#[test]
fn a_fallback_after_the_provider_gave_out_counts_in_review_total() {
    let w = limits(true);
    let mut script: Vec<Value> = (1..=9).map(|n| work(n, n > 3)).collect();
    script[6] = json!({ "files": { "f.txt": "7\n" }, "commit": "v7", "ends": "claude-usage-limit-made" });
    w.script(json!({ "worker": script, "reviewer": failing(9, "F1") }));
    let id = w.add("Gave out");
    delegate(&id);
    let t = settled(&id, "approval");
    assert_eq!((starts(&w).len(), sw::finish::rounds::spent(&t), review_history(&t).len()), (2, 7, 4), "{}", t.s("msg"));
    assert!(t.s("msg").starts_with("7 automatic rounds reached: 3 failed check, 3 review, 1 fallback agent (review.total)."), "{}", t.s("msg"));
    assert_eq!(motif(&id), "limite-revue");
}

#[test]
fn at_the_cap_no_fallback_takes_over_from_a_provider_that_gave_out() {
    let w = cut_world("30", json!({ "worker.fallback": "codex", "review.total": 1 }));
    w.script(json!({ "worker": [work(1, true), { "ends": "claude-usage-limit-made" }, work(2, true)], "reviewer": [major("Wrong"), pass()] }));
    let id = w.add("At the cap");
    delegate(&id);
    let t = settled(&id, "failed");
    assert_eq!((t.s("stage"), starts(&w).len(), motif(&id).as_str()), ("failed", 1, "limite-revue"), "{}", t.s("msg"));
    assert!(t.s("msg").starts_with("1 automatic round reached: 1 review (review.total). out of allowance"), "{}", t.s("msg"));
    assert_eq!(sw::notify::event_of(&t), "needs you");
    ok(&["retry", &id]);
    let t = settled(&id, "approval");
    assert_eq!((t.s("stage"), motif(&id).as_str()), ("approval", ""), "{}", t.at("failure"));
}

#[test]
fn a_report_whose_review_still_fails_at_the_cap_waits_under_the_motif() {
    let w = cut_world("30", json!({ "worker.fallback": "codex", "review.rounds": 3, "review.total": 7 }));
    let dir = sw::store::files::reports_dir().join("proj").join("1");
    std::fs::create_dir_all(&dir).unwrap(); std::fs::write(dir.join("report.md"), "found\n").unwrap();
    w.script(json!({ "worker": (1..=12).map(|n| json!({ "note": format!("Report {n}.") })).collect::<Vec<_>>(), "reviewer": failing_twice(4) }));
    let id = sw::actions::filing::add(&w.root, "Research", sw::actions::filing::AddOpts { settings: vec![("research.only".into(), json!(true))], ..Default::default() }).unwrap().t("id");
    delegate(&id);
    let t = settled(&id, "failed");
    assert_eq!((t.s("stage"), motif(&id).as_str(), review_history(&t).len()), ("failed", "limite-revue", 8), "{}", t.s("msg"));
    assert!(t.s("msg").starts_with("7 automatic rounds reached: 6 review, 1 fallback agent (review.total)."), "{}", t.s("msg"));
    assert_eq!(sw::notify::event_of(&t), "needs you");
    w.script(json!({ "worker": [{ "note": "Right now." }], "reviewer": [pass()] }));
    ok(&["retry", &id]);
    assert_eq!((settled(&id, "done").s("stage"), motif(&id).as_str()), ("done", ""));
}

/// The human starts it again from several places in the same instant: each found it stopped, one of them goes through.
#[test]
fn board_notify_runs_once_for_the_stopped_task() {
    let w = limits(false);
    let id = tck_0001(&w);
    ok(&["set", "board.notify", "tell-me"]);
    sw::store::tasks::set(&id, json!({ "notice": null })).unwrap(); // noted on the way, with no command set
    sw::notify::notify_pass(&[task(&id)]);
    sw::notify::notify_pass(&[task(&id)]);
    let ran = std::cell::RefCell::new(vec![]);
    sw::runner::drain_jobs(&|job, cmd, env| if job == "notify" { ran.borrow_mut().push((cmd.to_string(), env.to_vec())); });
    let env = vec![format!("HERDR_PROJECTS_ID={id}"), "HERDR_PROJECTS_TITLE=TCK-0001".into(), "HERDR_PROJECTS_EVENT=needs you".into()];
    assert_eq!(ran.into_inner(), vec![("tell-me".to_string(), env)]);
}

#[test]
fn the_other_tasks_of_the_repo_go_on() {
    let w = limits(false);
    let id = tck_0001(&w);
    w.script(json!({ "worker": [work(50, true)], "reviewer": [pass()] }));
    let other = w.add("Another");
    delegate(&other);
    let t = settled(&other, "approval");
    assert_eq!((t.s("stage"), motif(&other).as_str(), t.at("review").at("pass")), ("approval", "", &json!(true)), "{}", t.at("failure"));
    assert_eq!((task(&id).s("stage"), motif(&id).as_str()), ("approval", "limite-revue"));
}

#[test]
fn the_humans_approve_anyway_still_merges_at_the_limit() {
    let w = limits(false);
    let id = tck_0001(&w);
    ok(&["approve", &id, "--anyway"]);
    assert_eq!((task(&id).s("stage"), motif(&id).as_str()), ("merging", ""));
    let t = settled(&id, "done");
    assert_eq!(t.s("stage"), "done", "{}", t.at("failure"));
}

#[test]
fn a_report_with_limite_revue_is_refused_whoever_gives_it() {
    let w = world();
    w.script(json!({ "worker": [{ "status": "working" }] }));
    let id = w.add("Its own");
    delegate(&id);
    settle(&id);
    let before = task(&id);
    // the task's own agent, and a caller no pane names
    for who in [before.at("link").t("pane"), String::new()] {
        in_pane(&w, &who);
        let why = refused(&["report", &id, "--state", "blocked", "--motif", "limite-revue", "--msg", "why"]);
        assert!(why.contains("only the board"), "{why}");
        assert_eq!(task(&id), before);
    }
}

#[test]
fn a_count_that_cannot_be_read_is_at_the_limit() {
    for bad in [json!("6"), json!({}), json!([]), json!({ "n": "two" }), json!({ "n": -1 }), json!({ "n": 1.5 })] {
        let w = limits(false);
        w.script(json!({ "worker": [work(1, true), work(2, true)], "reviewer": failing(2, "F1") }));
        let id = w.add("Unreadable");
        sw::store::tasks::update(&id, |t| { t.put("autoRounds", bad.clone()); Ok(sw::store::tasks::Change::Write) }).unwrap();
        in_pane(&w, "");
        assert!(sw::finish::rounds::at_cap(&task(&id)), "{bad}");
        unsafe { std::env::set_var("CLAUDECODE", "1") } // a session's delegation: the count is not started again
        delegate(&id);
        let t = settled(&id, "approval");
        unsafe { std::env::remove_var("CLAUDECODE") }
        assert_eq!((motif(&id).as_str(), review_history(&t).len()), ("limite-revue", 1), "{bad}: {}", t.s("msg"));
        assert!(t.s("msg").contains("cannot be read"), "{bad}: {}", t.s("msg"));
    }
}
