//! `reopen` of a task whose worktree the clean-up removed: the worktree made again is prepared as a fresh one is, by the
//! repo's `workspace.setup`, before its agent starts (a launcher may refuse to start the program in a checkout that lacks
//! what the setup installs). A setup that fails opens nothing and leaves the task and the repo as they were.
use super::reopen::{merged, run};
use crate::common;
use common::*;
use serde_json::json;
use sw::json::*;
use sw::store::settings::{change::set_value, lookup::Scope};

/// A setup that writes down, outside the repo, each folder it ran in (the fake agent commits what is in its worktree).
fn noting(w: &World) -> std::path::PathBuf {
    let log = w.base.join("set-up.log");
    set_value("workspace.setup", &json!(format!("pwd -P >> '{}'", log.display())), &Scope::you()).unwrap();
    log
}

#[test]
fn the_worktree_made_again_is_set_up_before_its_agent_starts() {
    let w = world_with(Opts { repo: true, settings: json!({ "review.when": "never" }), ..Default::default() });
    let log = noting(&w);
    let (id, _, wt) = merged(&w);
    std::fs::remove_file(&log).unwrap(); // its first delegation's setup
    run(&w, &["reopen", &id]).unwrap();
    let real = std::fs::canonicalize(&wt).unwrap().display().to_string();
    assert_eq!(read(&log).lines().collect::<Vec<_>>(), vec![real.as_str()], "the setup ran once, in the worktree made again");
    assert_eq!(task(&id).s("stage"), "asks");
}

#[test]
fn a_setup_that_fails_opens_nothing_and_says_what_it_printed() {
    let w = world_with(Opts { repo: true, settings: json!({ "review.when": "never" }), ..Default::default() });
    let (id, _, wt) = merged(&w);
    let before = task(&id);
    let spaces = w.state().arr("workspaces").len();
    set_value("workspace.setup", &json!("echo no lockfile here; exit 3"), &Scope::you()).unwrap();
    let e = run(&w, &["reopen", &id]).unwrap_err();
    assert!(e.contains("echo no lockfile here; exit 3") && e.contains("no lockfile here"), "{e}");
    let t = task(&id);
    assert_eq!((t.s("stage"), t.at("link"), t.at("worktree"), t.at("chatRun")), (before.s("stage"), before.at("link"), before.at("worktree"), before.at("chatRun")));
    assert!(!wt.exists(), "the worktree it made is gone again");
    assert_eq!(w.state().arr("workspaces").len(), spaces, "no space was opened");
}

#[test]
fn a_launcher_that_refuses_to_start_the_program_is_quoted_in_the_refusal() {
    let w = world_with(Opts { repo: true, settings: json!({ "review.when": "never" }), ..Default::default() });
    let (id, _, _) = merged(&w);
    w.patch(|s| s["quitsWith"] = json!({ "claude": "## Selected project\nFAIL project executable openspec\n       → Install the selected package pins\n1 FAIL, 0 WARN" }));
    let e = run(&w, &["reopen", &id]).unwrap_err();
    assert!(e.starts_with("claude quit as it started: ") && e.contains("FAIL project executable openspec"), "{e}");
    assert!(e.contains("1 FAIL, 0 WARN") && !e.contains("behind a launcher"), "{e}");
}
