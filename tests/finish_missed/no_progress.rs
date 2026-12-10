//! A task whose agent works with no progress for `board.noProgressAfter` (45 minutes): no file changed in its worktree,
//! no commit, no report. Its row says so under needs you, its agent goes on and is sent nothing (no_progress.rs); a task
//! that advances is never said to be stuck. Through the keeper's own measure, the clock moved by the test.
use crate::common;
use common::*;
use serde_json::json;
use std::path::PathBuf;
use sw::json::*;

fn look(w: &World) { sw::no_progress::tick(&sw::flow::live::board_for(&w.socket), sw::clock::now()); flush(); }
fn o(v: serde_json::Value) -> Obj { v.as_object().cloned().unwrap() }
fn minutes(n: i64) { sw::clock::advance(n * 60_000); }
/// A task whose agent is at work in its worktree, for herdr.
fn at_work(w: &World) -> (String, PathBuf) {
    w.script(json!({ "worker": [{ "note": "On it.", "ready": false }] }));
    let id = w.add("Sort the mail");
    delegate(&id);
    settle(&id);
    let pane = task(&id).at("link").t("pane");
    set_status(w, &pane, "working");
    settle(&id);
    assert_eq!(row(&id).s("state"), "working", "{:?}", row(&id));
    (id.clone(), PathBuf::from(task(&id).t("worktree")))
}
fn the_world() -> World { let w = world_with(Opts { repo: true, settings: json!({ "worker.agent": "claude", "review.when": "never", "board.stuckAfter": "none", "board.silentAfter": "none" }), ..Default::default() }); sw::clock::set(Some(sw::clock::now())); w }
fn stalled(id: &str) -> bool { let r = row(id); r.s("state") == "blocked" && r.s("note").starts_with(sw::no_progress::REASON) }

#[test]
fn an_agent_at_work_with_nothing_changed_for_45_minutes_needs_you_and_goes_on() {
    let w = the_world();
    let (id, _) = at_work(&w);
    let pane = task(&id).at("link").t("pane");
    let sent = prompts(&w, &pane).len();
    look(&w);
    minutes(44); look(&w);
    assert!(!stalled(&id), "{:?}", row(&id));
    minutes(2); look(&w);
    let r = row(&id);
    assert!(stalled(&id), "{} {} {:?}", r.s("note"), r.s("state"), task(&id).at("progress"));
    assert_eq!(r.s("note"), "Working, no progress for 46m: no file changed, no commit, no report");
    assert_eq!(sw::shown::states::group_of(&r), "needs you");
    // never stopped nor told: its stage stays, nothing is typed to it
    assert_eq!(task(&id).s("stage"), "working");
    assert_eq!(prompts(&w, &pane).len(), sent);
}

#[test]
fn a_file_changed_a_commit_or_a_report_page_is_progress_and_a_task_that_advances_is_never_said_stuck() {
    let w = the_world();
    let (id, tree) = at_work(&w);
    look(&w);
    for step in 0..4 {
        minutes(30);
        if step % 2 == 0 { std::fs::write(tree.join("notes.txt"), format!("step {step}\n")).unwrap(); }
        else { git(&tree, &["add", "-A"]); git(&tree, &["commit", "-qm", &format!("step {step}")]); }
        look(&w);
        assert!(!stalled(&id), "at step {step}: {:?}", row(&id));
    }
    // the same file written again, already changed for git: progress too
    minutes(30); std::fs::write(tree.join("notes.txt"), "again\n").unwrap(); look(&w);
    std::fs::write(tree.join("notes.txt"), "and again, longer\n").unwrap(); minutes(30); look(&w);
    assert!(!stalled(&id), "{:?}", row(&id));
    // a report page written in the task's own report folder, outside the worktree: progress too
    let reports = sw::research::report_folder(&task(&id));
    std::fs::create_dir_all(&reports).unwrap();
    minutes(30); std::fs::write(reports.join("report.md"), "# Findings\n").unwrap(); look(&w);
    minutes(30); std::fs::write(reports.join("report.md"), "# Findings\n\nMore.\n").unwrap(); look(&w);
    assert!(!stalled(&id), "{:?}", row(&id));
    // then nothing: said once it is 45 minutes, and the next change takes the row back
    minutes(46); look(&w);
    assert!(stalled(&id), "{:?}", row(&id));
    std::fs::write(tree.join("notes.txt"), "back\n").unwrap(); look(&w);
    minutes(1); look(&w);
    assert!(!stalled(&id), "{:?}", row(&id));
}

#[test]
fn a_report_or_a_new_turn_since_the_last_look_counts_and_a_task_never_measured_is_never_said() {
    let _w = the_world();
    let t = |extra: serde_json::Value| { let mut t = o(json!({ "progress": { "mark": "m", "at": 1000, "report": 2 }, "reportSeq": 2 })); for (k, v) in o(extra) { t.insert(k, v); } t };
    let late = 1000 + 46 * 60_000;
    assert!(sw::no_progress::stalled_for(&t(json!({})), late).is_some());
    assert_eq!(sw::no_progress::stalled_for(&t(json!({ "reportSeq": 3 })), late), None, "a report since");
    assert_eq!(sw::no_progress::stalled_for(&t(json!({ "armedAt": late - 60_000 })), late), None, "a turn set going since");
    assert_eq!(sw::no_progress::stalled_for(&o(json!({ "reportSeq": 2 })), late), None, "never measured");
}

#[test]
fn a_renamed_file_with_an_accent_is_read_and_an_agent_back_at_work_after_a_rest_starts_from_then() {
    let w = the_world();
    let (id, tree) = at_work(&w);
    let pane = task(&id).at("link").t("pane");
    std::fs::write(tree.join("idée.md"), "une idée\n").unwrap();
    git(&tree, &["add", "-A"]); git(&tree, &["commit", "-qm", "idée"]);
    git(&tree, &["mv", "idée.md", "été.md"]);
    look(&w);
    assert!(task(&id).at("progress").b("mark"), "{:?}", task(&id).at("progress"));
    // at rest an hour, measured all along; then at work again, typed in its own terminal: from then, not from the last mark
    set_status(&w, &pane, "idle"); settle(&id);
    for _ in 0..6 { minutes(10); look(&w); }
    set_status(&w, &pane, "working"); settle(&id); look(&w);
    assert!(!stalled(&id), "{:?}", row(&id));
    minutes(46); look(&w);
    assert!(stalled(&id), "{:?}", row(&id));
}

#[test]
fn the_keeper_at_its_default_settings_never_stops_nor_tells_an_agent_said_to_have_no_progress() {
    let w = world_with(Opts { repo: true, settings: json!({ "worker.agent": "claude", "review.when": "never" }), ..Default::default() });
    sw::clock::set(Some(sw::clock::now()));
    let (id, _) = at_work(&w);
    let pane = task(&id).at("link").t("pane");
    let sent = prompts(&w, &pane).len();
    let keep = || { sw::keeper::tick_once(&w.socket, false); sw::runner::drain_jobs(&|j, id, x| { sw::jobs::run_job(j, id, x); flush(); }); flush(); };
    keep();
    for _ in 0..18 { minutes(10); keep(); }
    assert!(stalled(&id), "{:?}", row(&id));
    let t = task(&id);
    assert_eq!(t.s("stage"), "working");
    assert!(!t.b("asleep"), "never put to sleep");
    assert_eq!(t.at("link").s("pane"), pane, "its pane stays");
    assert_eq!(prompts(&w, &pane).len(), sent, "{:?}", prompts(&w, &pane));
}
