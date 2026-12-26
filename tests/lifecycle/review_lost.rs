//! A review that stopped while its reviewer showed a dialog (stage "reviewneeds"): with its runner dead or gone it is
//! started again once, then fails with what to do; with its runner alive nothing changes, however long the wait; one
//! given up is written in the task's runner.log with its reason; `retry` starts it again only when no reviewer is left.
use crate::common;
use common::*;
use serde_json::{json, Value};
use sw::actions::finish_line::{retry, send_error};
use sw::housekeeping::{housekeeping, Force};
use sw::json::*;
use sw::store::tasks::{get, patch};

const DIALOG: &str = "The reviewer shows a dialog: open it and answer";
fn jobs_of(id: &str) -> Vec<String> { sw::runner::JOBS.with(|j| j.borrow().iter().filter(|j| j.1 == id).map(|j| j.0.clone()).collect()) }
fn lose_jobs() { sw::runner::JOBS.with(|j| j.borrow_mut().clear()); }
fn pass(w: &World) { housekeeping(&w.socket, Force::Yes); }
fn log_of(id: &str) -> String { read(&sw::store::files::dir_of(id).join("runner.log")) }
fn work() -> Value { json!({ "files": { "f.txt": "v1\n" }, "commit": "v1", "note": "Did v1." }) }
fn verdict() -> Value { json!({ "verdict": { "meets": true, "findings": [], "text": "Looks right." } }) }
fn dead() -> Value { json!({ "pid": i32::MAX, "start": "gone", "started": sw::clock::now(), "job": "finish" }) }
/// A task whose work is done, put where a review that showed a dialog left it. `runner`: its marker.
fn at_dialog(w: &World, runner: Value) -> String {
    let id = to_approval(w, "Work");
    lose_jobs();
    patch(&id, |t| { t.put("stage", "reviewneeds"); t.put("msg", DIALOG); t.put("runner", runner); t.put("review", Value::Null); }).unwrap();
    id
}
/// Settles the task while another thread, as soon as the reviewer shows its dialog, does `then` to it; `times` times.
fn cut_at_dialog(id: &str, times: usize, then: fn(&mut Obj)) -> Obj {
    let id2 = id.to_string();
    let stop = std::sync::Arc::new(std::sync::atomic::AtomicBool::new(false));
    let s2 = stop.clone();
    let cut = std::thread::spawn(move || {
        let mut left = times;
        while left > 0 && !s2.load(std::sync::atomic::Ordering::SeqCst) {
            if get(&id2).is_some_and(|t| t.s("stage") == "reviewneeds") {
                patch(&id2, then).unwrap(); left -= 1;
                while !s2.load(std::sync::atomic::Ordering::SeqCst) && get(&id2).is_some_and(|t| t.s("stage") == "reviewneeds") { std::thread::sleep(std::time::Duration::from_millis(2)); }
            }
            std::thread::sleep(std::time::Duration::from_millis(2));
        }
    });
    sw::runner::drain_jobs(&|job, id, extra| { sw::jobs::run_job(job, id, extra); flush(); });
    stop.store(true, std::sync::atomic::Ordering::SeqCst);
    cut.join().unwrap();
    task(id)
}

#[test]
fn a_review_at_a_dialog_whose_runner_died_is_started_again_once_then_fails_with_what_to_do() {
    let w = world();
    let id = at_dialog(&w, dead());
    pass(&w);
    let t = task(&id);
    assert_eq!((t.t("stage"), t.i("retried"), t.at("runner").clone()), ("checking".to_string(), 1, json!(null)));
    assert_eq!(jobs_of(&id), vec!["pipeline"], "started again, once");
    assert!(log_of(&id).contains("tried again"), "{}", log_of(&id));
    // the second one is lost at its dialog too
    lose_jobs();
    patch(&id, |t| { t.put("stage", "reviewneeds"); t.put("msg", DIALOG); t.put("runner", dead()); }).unwrap();
    pass(&w);
    let t = task(&id);
    assert_eq!(t.s("stage"), "failed");
    assert_eq!(t.s("msg"), "The review stopped twice without a verdict");
    let f = t.at("failure");
    assert!(f.s("detail").contains("runner.log") && f.s("next").contains("herdr-projects retry"), "{f}");
    assert!(jobs_of(&id).is_empty(), "nothing started a third time");
    // what it says to do reviews again, with nothing sent to the agent
    w.script(json!({ "reviewer": [verdict()] }));
    assert!(send_error(&id).unwrap().msg.contains("trying again"));
    assert_eq!((task(&id).t("stage"), task(&id).i("retried")), ("checking".to_string(), 0));
    assert_eq!(settle(&id).s("stage"), "approval");
}

#[test]
fn a_review_at_a_dialog_with_no_runner_at_all_is_started_again_after_the_grace() {
    let w = world();
    let id = at_dialog(&w, Value::Null);
    pass(&w);
    assert_eq!((task(&id).t("stage"), task(&id).i("retried")), ("reviewneeds".to_string(), 0), "within the grace");
    sw::clock::advance(sw::hook::GRACE_MS + 1000);
    w.script(json!({ "reviewer": [verdict()] }));
    pass(&w);
    assert_eq!((task(&id).t("stage"), task(&id).i("retried")), ("checking".to_string(), 1));
    assert_eq!(jobs_of(&id), vec!["pipeline"]);
    let t = settle(&id);
    assert_eq!((t.t("stage"), t.i("retried")), ("approval".to_string(), 0), "{}", t.at("failure"));
}

#[test]
fn a_review_at_a_dialog_with_its_runner_alive_is_left_alone_however_long_and_takes_no_slot() {
    let w = world();
    let id = at_dialog(&w, Value::Object(sw::store::files::marker()));
    let before = task(&id);
    for _ in 0..3 { sw::clock::advance(6 * 3600 * 1000); pass(&w); }
    let t = task(&id);
    assert_eq!((t.t("stage"), t.t("msg"), t.i("retried")), ("reviewneeds".to_string(), DIALOG.to_string(), 0));
    assert_eq!(t.at("runner"), before.at("runner"));
    assert!(jobs_of(&id).is_empty());
    // it waits for the human: not at work, and in no slot
    assert_eq!(row(&id).s("state"), "blocked");
    assert!(!sw::store::files::SLOT_STAGES.contains(&"reviewneeds") && !sw::store::files::RUNNER_STAGES.contains(&"reviewneeds"));
}

#[test]
fn a_review_given_up_at_its_dialog_says_why_in_the_log_and_the_task_goes_on_by_itself() {
    let w = world();
    w.script(json!({ "worker": [work()], "reviewer": [{ "status": "blocked" }, verdict()] }));
    let id = w.add("Work");
    delegate(&id);
    lose_first_jobs(&id);
    let t = cut_at_dialog(&id, 1, |t| t.put("armedAt", t.i("armedAt") + 1));
    assert_eq!((t.t("stage"), t.at("runner").clone(), t.at("link").at("reviewer").clone()), ("reviewing".to_string(), json!(null), json!(null)), "{}", t.at("failure"));
    assert_ne!(t.s("msg"), DIALOG, "its window is closed: nobody is asked to answer it");
    let log = log_of(&id);
    assert!(regex::Regex::new(r"(?m)^\d{4}-\d\d-\d\dT\S+Z review given up with no verdict: a new turn started$").unwrap().is_match(&log), "{log}");
    sw::clock::advance(sw::hook::GRACE_MS + 1000);
    pass(&w);
    assert_eq!(jobs_of(&id), vec!["pipeline"]);
    assert_eq!(settle(&id).s("stage"), "approval");
}

#[test]
fn a_review_given_up_because_another_runner_took_over_leaves_that_ones_reviewer_and_stage() {
    let w = world();
    w.script(json!({ "worker": [work()], "reviewer": [{ "status": "blocked" }] }));
    let id = w.add("Work");
    delegate(&id);
    lose_first_jobs(&id);
    // process 1 always lives: another runner, with a reviewer of its own in the task's pane
    let t = cut_at_dialog(&id, 1, |t| {
        let start = sw::store::files::proc_start(1);
        t.put("runner", json!({ "pid": 1, "start": start, "started": sw::clock::now(), "job": "finish" }));
        let pane = t.at("link").t("pane");
        t.obj_mut("link").put("reviewer", json!({ "pane": pane, "tab": "other" }));
        t.put("msg", "theirs");
    });
    assert_eq!((t.t("stage"), t.t("msg"), t.at("link").at("reviewer").t("tab")), ("reviewneeds".into(), "theirs".into(), "other".into()));
    assert!(log_of(&id).contains("review given up with no verdict: another runner took over"), "{}", log_of(&id));
}

#[test]
fn a_review_given_up_twice_at_its_dialog_fails_instead_of_starting_over_for_ever() {
    let w = world();
    w.script(json!({ "worker": [work()], "reviewer": [{ "status": "blocked" }, { "status": "blocked" }, { "status": "blocked" }] }));
    let id = w.add("Work");
    delegate(&id);
    lose_first_jobs(&id);
    for n in 1..=2 {
        cut_at_dialog(&id, 1, |t| t.put("armedAt", t.i("armedAt") + 1));
        assert_eq!(log_of(&id).matches("review given up").count(), n, "{}", log_of(&id));
        sw::clock::advance(sw::hook::GRACE_MS + 1000);
        pass(&w);
    }
    let t = task(&id);
    assert_eq!((t.s("stage"), t.s("msg")), ("failed", "The review stopped twice without a verdict"));
    assert!(jobs_of(&id).is_empty());
}

#[test]
fn a_review_that_ends_with_no_verdict_says_why_in_the_log_each_time() {
    let w = cut_world("30,30", json!({}));
    w.script(json!({ "worker": [work()], "reviewer": [{ "ends": "codex-finished-made" }, { "ends": "codex-finished-made" }] }));
    let id = w.add("No verdict");
    delegate(&id);
    assert_eq!(settle(&id).s("stage"), "failed");
    let log = log_of(&id);
    assert_eq!(regex::Regex::new(r"(?m)^\d{4}-\d\d-\d\dT\S+Z review ended with no verdict: the reviewer finished without a verdict").unwrap().find_iter(&log).count(), 2, "{log}");
}

#[test]
fn retry_starts_a_review_again_whose_reviewer_is_gone_and_leaves_one_that_shows_its_dialog() {
    let w = world();
    for how in [retry, send_error] {
        let id = at_dialog(&w, Value::Null);
        w.script(json!({ "reviewer": [verdict()] }));
        assert!(how(&id).unwrap().msg.contains("reviewing again"));
        assert_eq!((task(&id).t("stage"), jobs_of(&id)), ("checking".to_string(), vec!["pipeline".to_string()]));
        assert_eq!(settle(&id).s("stage"), "approval");
        // its reviewer is there, with its dialog: said, and nothing is closed or started
        lose_jobs();
        let pane = task(&id).at("link").t("pane");
        patch(&id, |t| { t.put("stage", "reviewneeds"); t.put("msg", DIALOG); t.obj_mut("link").put("reviewer", json!({ "pane": pane, "tab": "t9" })); }).unwrap();
        let closed = calls(&w).iter().filter(|c| c.contains("close")).count();
        let e = how(&id).err().unwrap().msg;
        assert!(e.contains("its reviewer is still there") && e.contains("answer"), "{e}");
        assert_eq!((task(&id).t("stage"), jobs_of(&id).len()), ("reviewneeds".to_string(), 0));
        assert_eq!(calls(&w).iter().filter(|c| c.contains("close")).count(), closed);
        // its runner is alive and its reviewer just went: that runner sees it by itself
        patch(&id, |t| { t.obj_mut("link").put("reviewer", Value::Null); t.put("runner", Value::Object(sw::store::files::marker())); }).unwrap();
        assert!(how(&id).err().unwrap().msg.contains("busy"));
        patch(&id, |t| { t.put("runner", Value::Null); t.put("stage", "done"); }).unwrap();
        w.script(json!({}));
    }
}

#[test]
fn retry_at_a_dialog_says_the_answer_is_read_only_while_a_runner_is_there_to_read_it() {
    let w = world();
    let id = at_dialog(&w, Value::Object(sw::store::files::marker()));
    let pane = task(&id).at("link").t("pane");
    patch(&id, |t| t.obj_mut("link").put("reviewer", json!({ "pane": pane, "tab": "t9" }))).unwrap();
    let said = |how: fn(&str) -> sw::err::Res<sw::actions::shared::Said>| how(&id).err().unwrap().msg;
    for how in [retry, send_error] {
        // its runner lives: it sees the answer
        patch(&id, |t| { t.put("runner", Value::Object(sw::store::files::marker())); t.put("retried", 0); }).unwrap();
        assert!(said(how).contains("the review goes on by itself"), "{}", said(how));
        for gone in [dead(), Value::Null] {
            // nobody reads it any more: what comes is a new review, or the failure once that one was used
            patch(&id, |t| { t.put("runner", gone.clone()); t.put("retried", 0); }).unwrap();
            let e = said(how);
            assert!(!e.contains("goes on by itself") && e.contains("nothing reads your answer") && e.contains("starts a new review by itself"), "{e}");
            patch(&id, |t| t.put("retried", 1)).unwrap();
            let e = said(how);
            assert!(!e.contains("goes on by itself") && e.contains("nothing reads your answer") && e.contains("fails by itself") && e.contains("retry it again then"), "{e}");
        }
    }
    assert_eq!((task(&id).t("stage"), jobs_of(&id).len()), ("reviewneeds".to_string(), 0));
    assert_eq!(task(&id).at("link").at("reviewer").s("tab"), "t9", "nothing was closed");
}
/// The agent's start and its turn, up to the finish runner that holds the review: that one is left to run.
fn lose_first_jobs(id: &str) {
    for _ in 0..12 {
        if jobs_of(id) == vec!["finish"] { return; }
        sw::runner::drain_jobs(&|job, id, extra| { if job != "finish" { sw::jobs::run_job(job, id, extra); } flush(); });
        flush();
        let t = task(id);
        if t.at("link").b("pane") { sw::hook::on_pane(&sw::herdr::cli::current_socket(), t.at("link").s("pane")); }
    }
    panic!("the agent's turn never ended: {}", task(id).s("stage"));
}
