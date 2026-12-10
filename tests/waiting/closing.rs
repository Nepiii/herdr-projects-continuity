//! A task that waits (it asks you, wants your yes, failed) keeps its space: its archive and clear are the human's, or a
//! coordinator's under `approve.coordinator yes`; a coordinator under `no` and a task's session are refused, and the task
//! is left as it was. A done task archives for anyone (docs/task-endings.md).
use crate::common;
use common::*;
use serde_json::json;
use sw::actions::archive::{archive, clear};
use sw::json::*;

fn at_work(w: &World, title: &str) -> String {
    w.script(json!({ "worker": [{ "status": "working" }] }));
    let id = w.add(title);
    delegate(&id);
    assert_eq!(settle(&id).s("stage"), "working");
    id
}
/// The task as if it waited at `stage`, its agent at rest.
fn waiting(id: &str, stage: &str) {
    sw::store::tasks::reopen(id, |t| { t.put("stage", stage); if stage == "asks" { t.put("kind", "question"); } t.put("msg", "Which format?"); Ok(sw::store::tasks::Change::Write) }).unwrap();
}
fn as_coordinator<T>(f: impl FnOnce() -> T) -> T { let _co = sw::who_speaks::from_afar("coordinator"); f() }
fn as_session<T>(f: impl FnOnce() -> T) -> T { sw::who_speaks::set_terminal(Some(false)); let out = f(); sw::who_speaks::set_terminal(Some(true)); out }
fn space_open(w: &World, id: &str) -> bool { let ws = task(id).at("link").t("workspace"); !ws.is_empty() && w.state().arr("workspaces").iter().any(|x| x.s("workspace_id") == ws) }

#[test]
fn a_task_that_waits_is_archived_by_you_but_not_by_a_session_nor_by_a_coordinator_under_no() {
    let w = world();
    for stage in ["asks", "approval", "failed"] {
        let id = at_work(&w, &format!("Waits at {stage}"));
        waiting(&id, stage);
        for (who, e) in [("session", as_session(|| archive(&id)).err()), ("coordinator", as_coordinator(|| archive(&id)).err())] {
            let e = e.unwrap_or_else(|| panic!("{stage}: a {who}'s archive passed")).msg;
            assert!(e.contains("not archived") && e.contains("approve.coordinator yes"), "{stage} {who}: {e}");
            let t = task(&id);
            assert!(!t.b("archivedAt") && t.s("stage") == stage, "{stage} {who}: {t:?}");
            assert!(space_open(&w, &id), "{stage} {who}: its space stays");
        }
        let e = as_session(|| clear(&id)).err().expect("a session's clear").msg;
        assert!(e.contains("not cleared"), "{stage}: {e}");
        assert!(sw::store::tasks::get(&id).is_some());
        archive(&id).unwrap_or_else(|e| panic!("{stage}: yours: {}", e.msg));
        assert!(task(&id).b("archivedAt") && !space_open(&w, &id), "{stage}");
    }
}

#[test]
fn under_approve_coordinator_yes_a_coordinator_archives_a_task_that_waits_and_a_session_still_does_not() {
    let w = world();
    common::pilot::cli(&["set", "approve.coordinator", "yes"]).unwrap();
    let id = at_work(&w, "Asks you");
    waiting(&id, "asks");
    assert!(as_session(|| archive(&id)).is_err());
    as_coordinator(|| archive(&id)).unwrap_or_else(|e| panic!("{}", e.msg));
    assert!(task(&id).b("archivedAt"));
}

#[test]
fn a_done_task_is_archived_by_anyone() {
    let w = world();
    let id = at_work(&w, "Done");
    sw::actions::filing::report(&id, sw::actions::filing::Report { state: "done".into(), ..Default::default() }).unwrap();
    assert_eq!(settle(&id).s("stage"), "done");
    as_session(|| archive(&id)).unwrap_or_else(|e| panic!("{}", e.msg));
    assert!(task(&id).b("archivedAt"));
}

#[test]
fn a_project_whose_tasks_work_or_wait_is_archived_by_you_not_by_a_coordinator_under_no_and_nothing_is_stopped() {
    let w = world();
    let working = at_work(&w, "At work");
    let asks = at_work(&w, "Asks you");
    waiting(&asks, "asks");
    let repo = working.split('/').next().unwrap().to_string();
    let e = as_coordinator(|| sw::actions::archive_project::archive_project(&repo)).err().expect("a coordinator under no").msg;
    assert!(e.contains("not archived") && e.contains("approve.coordinator yes"), "{e}");
    assert_eq!((task(&working).s("stage"), task(&asks).s("stage")), ("working", "asks"));
    assert!(!sw::store::archived_repos::is_archived(&repo));
    sw::actions::archive_project::archive_project(&repo).unwrap_or_else(|e| panic!("{}", e.msg));
    assert!(task(&working).b("archivedAt") && task(&asks).b("archivedAt"));
}

#[test]
fn a_session_still_marks_done_a_task_no_agent_works_on() {
    let w = world();
    let id = w.add("Tracked by hand");
    as_session(|| sw::actions::filing::report(&id, sw::actions::filing::Report { state: "done".into(), ..Default::default() })).unwrap_or_else(|e| panic!("{}", e.msg));
    assert_eq!(task(&id).s("stage"), "done");
}

#[test]
fn no_time_ends_a_task_that_waits_however_long_nobody_answers() {
    let w = world();
    let ids: Vec<(String, &str)> = ["asks", "approval", "failed"].into_iter().map(|st| { let id = at_work(&w, &format!("Waits at {st}")); waiting(&id, st); (id, st) }).collect();
    for _ in 0..4 {
        sw::clock::advance(7 * 24 * 3600 * 1000);
        sw::housekeeping::housekeeping(&w.socket, sw::housekeeping::Force::Yes);
        for (id, _) in &ids { settle(id); }
    }
    for (id, st) in &ids {
        let t = task(id);
        assert_eq!(t.s("stage"), *st, "{t:?}");
        assert!(!t.b("archivedAt") && t.at("tidy").is_null() && !t.b("cleaned"), "{st}: {t:?}");
        assert!(std::path::Path::new(t.s("worktree")).is_dir(), "{st}: its worktree stays");
        assert!(sw::store::repos::git_out(&w.root, &["rev-parse", "--verify", &format!("refs/heads/{}", t.s("branch"))]).is_ok(), "{st}: its branch stays");
    }
}
