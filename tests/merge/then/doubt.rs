//! In doubt, the after-merge step is never skipped: a task is done only once its step ran and passed, or was proven
//! needless on the merge commit, present here. A file that cannot be read, a commit missing from the clone, a path
//! git names in any bytes: the task waits for you, with the reason. Run again by hand it keeps `mainRed: stop`, and one
//! task's step never runs twice at once.
use super::*;
use crate::common;

/// The task waits for you, with the reason, and is never done; nothing ran.
fn waits_for_you(id: &str, why: &str) {
    let t = task(id);
    assert_eq!((t.s("stage"), t.at("blocked").s("motif"), t.at("blocked").s("by")), ("asks", "irreversible", "board"), "{} · {}", t.s("stage"), t.s("msg"));
    assert!(t.s("msg").contains(why), "{}", t.s("msg"));
}

#[test]
fn whatever_a_path_under_the_declared_folder_is_called_the_step_runs() {
    for name in ["db/plain.sql", "db/accent-é.sql", "db/a b.sql", "db/q\"t.sql", "db/tab\tx.sql", "db/ü/ß.sql"] {
        let w = world_of(step(json!({ "paths": ["db"] })), json!({}));
        w.script(json!({ "worker": [{ "files": { name: "v1\n" }, "commit": "v1", "note": "Did v1." }] }));
        let id = to_approval(&w, "Migration");
        merge(&id, &[]);
        assert_eq!((task(&id).s("stage"), runs(&w).len()), ("done", 1), "{name}");
        drop(w);
    }
}

#[test]
fn a_file_that_cannot_be_read_at_the_merge_commit_holds_the_task_for_you_never_done() {
    for (file, why) in [("{\"merge.then\": {\"commands\": [\"x\"]}", "not valid JSON"), ("[1]", "not a JSON object"), ("{\"merge.then\": {\"commands\": []}}", "merge.then"), ("{\"merge\": {\"then\": 7}}", "merge.then"), ("\n", "vide"), ("   ", "vide"), ("", "vide")] {
        let w = world_of(step(json!({})), json!({}));
        w.script(json!({ "worker": [{ "files": { "f.txt": "v1\n", ".herdr-projects.json": file }, "commit": "v1", "note": "Did v1." }] }));
        let id = to_approval(&w, "Migration");
        merge(&id, &[]);
        waits_for_you(&id, why);
        assert!(runs(&w).is_empty(), "{file}");
        drop(w);
    }
}

#[test]
fn a_merge_commit_missing_from_the_clone_is_fetched_and_one_that_cannot_be_holds_the_task_for_you() {
    let w = world_with(Opts { repo: true, origin: true, settings: json!({ "review.when": "never", "board.notify": "tell-me" }), repo_settings: Some(json!({ "merge.then": step(json!({})) })), ..Default::default() });
    // Merged at the remote from another clone: neither its head nor its merge commit is in the board's clone yet.
    let other = w.base.join("other-clone");
    git(&w.base, &["clone", "-q", &w.base.join("origin.git").display().to_string(), &other.display().to_string()]);
    std::fs::write(other.join("f.txt"), "far\n").unwrap();
    git(&other, &["add", "-A"]); git(&other, &["-c", "user.email=a@b", "-c", "user.name=a", "commit", "-qm", "far"]); git(&other, &["push", "-q", "origin", "HEAD:main"]);
    let far = git(&other, &["rev-parse", "HEAD"]);
    assert!(common::worktrees::git(&w.root, &["cat-file", "-e", &format!("{far}^{{commit}}")]).is_err());
    let id = w.add("Merged elsewhere");
    let t = task(&id);
    assert!(sw::land::then::decide::owed(&t, &w.root, &far, &far), "fetched, it names the step and the work touches its paths");
    // One that cannot be fetched at all: the task waits for you, never done.
    let gone = "1".repeat(40);
    assert!(sw::land::then::decide::owed(&t, &w.root, &gone, &gone));
    sw::store::tasks::patch(&id, |t| { t.put("stage", "aftermerge"); t.put("mergeThen", json!({ "state": "running", "commit": gone, "runs": 0 })); }).unwrap();
    sw::land::then::run::after_main(&id, false);
    waits_for_you(&id, "introuvable");
}

#[test]
fn run_again_by_hand_a_step_held_by_a_red_main_stays_held() {
    let w = world_of(step(json!({ "mainRed": "stop" })), json!({ "check.command": "git symbolic-ref -q HEAD" }));
    let id = to_approval(&w, "Migration");
    merge(&id, &[]);
    assert_eq!((task(&id).s("stage"), runs(&w).len()), ("failed", 0));
    sw::land::then::again::merge_then(&id).unwrap();
    drive(&[&id]);
    assert_eq!((task(&id).s("stage"), task(&id).at("mergeThen").i("runs"), runs(&w).len()), ("failed", 0, 0), "{}", task(&id).s("msg"));
}

#[test]
fn run_again_while_the_check_on_main_has_not_handed_over_the_step_runs_once_after_it() {
    let w = world_of(step(json!({})), json!({ "check.command": "echo main >> \"$HERDR_PROJECTS_REPO/../then.log\"" }));
    let id = to_approval(&w, "Migration");
    finish_line::approve(&id, None, false).unwrap();
    let kept = std::cell::RefCell::new(vec![]);
    for _ in 0..6 { sw::runner::drain_jobs(&|job, i, extra| if job == "maincheck" { kept.borrow_mut().push((i.to_string(), extra.to_vec())) } else if job != "notify" { sw::jobs::run_job(job, i, extra); flush(); }); }
    assert_eq!(task(&id).s("stage"), "aftermerge");
    let before = runs(&w).len();
    // Asked again before the check on main ran: nothing runs ahead of it.
    let _ = sw::land::then::again::merge_then(&id);
    drive(&[&id]);
    assert!(!runs(&w)[before..].iter().any(|l| l.starts_with(&id)), "the step ran before the check on main: {:?}", runs(&w));
    for (i, e) in kept.into_inner() { sw::jobs::run_job("maincheck", &i, &e); }
    drive(&[&id]);
    let log: Vec<String> = runs(&w)[before..].to_vec();
    assert_eq!(log.iter().filter(|l| l.starts_with(&id)).count(), 1, "{log:?}");
    assert_eq!(log.first().map(String::as_str), Some("main"), "{log:?}");
    let t = task(&id);
    assert_eq!((t.s("stage"), t.at("mergeThen").i("runs")), ("done", 1));
}

#[test]
fn the_agent_round_keeps_the_count_of_lost_steps() {
    let w = world_of(step(json!({})), json!({}));
    w.script(json!({ "worker": [{ "files": { "f.txt": "v1\n" }, "commit": "v1", "note": "Did v1." }, { "status": "working" }] }));
    let id = to_approval(&w, "Migration");
    code(&w, 11);
    merge(&id, &[]);
    assert_eq!(task(&id).s("stage"), "failed");
    sw::store::tasks::patch(&id, |t| { t.put("retried", 3); }).unwrap();
    // Run again by hand, it gives agent: up to the new round the board starts, what that round does being its own.
    code(&w, 10);
    sw::land::then::again::merge_then(&id).unwrap();
    let mut round = false;
    for _ in 0..6 { sw::runner::drain_jobs(&|job, i, extra| if job == "delegate" { } else if job != "notify" { sw::jobs::run_job(job, i, extra); flush(); }); if task(&id).at("mergeThen").i("sent") == 1 { round = true; break; } }
    assert!(round, "sent back: {}", task(&id).s("stage"));
    assert_eq!(task(&id).i("retried"), 3);
}

#[test]
fn a_merge_commit_that_cannot_be_fetched_holds_the_task_even_where_nothing_here_names_a_step() {
    let w = world_with(Opts { repo: true, origin: true, settings: json!({ "review.when": "never" }), ..Default::default() });
    // Made in another clone and never pushed: the board cannot fetch it, and nothing it has names a step.
    let other = w.base.join("other-clone");
    git(&w.base, &["clone", "-q", &w.base.join("origin.git").display().to_string(), &other.display().to_string()]);
    std::fs::write(other.join(".herdr-projects.json"), json!({ "merge.then": step(json!({})) }).to_string()).unwrap();
    std::fs::write(other.join("f.txt"), "far\n").unwrap();
    git(&other, &["add", "-A"]); git(&other, &["-c", "user.email=a@b", "-c", "user.name=a", "commit", "-qm", "far"]);
    let far = git(&other, &["rev-parse", "HEAD"]);
    let id = w.add("Merged elsewhere");
    assert!(sw::land::then::decide::owed(&task(&id), &w.root, &far, &far), "in doubt it is owed");
    assert!(sw::land::then::decide::owed(&task(&id), &w.root, "", ""), "a merge commit GitHub did not name: owed");
}

#[test]
fn a_second_runner_of_the_same_step_finds_the_first_one_s_receipt_and_runs_nothing() {
    let w = world_of(step(json!({})), json!({}));
    let id = to_approval(&w, "Migration");
    code(&w, 11);
    merge(&id, &[]);
    sw::land::then::again::merge_then(&id).unwrap();
    // Two runners took the same task as it stood: the second goes once the first has published its result.
    let seen = task(&id);
    let before = runs(&w).len();
    code(&w, 0);
    sw::land::then::run::go(&seen, sw::land::then::run::Mode::Asked, false);
    let proof = task(&id).at("mergeThen").t("proof");
    let first = read(std::path::Path::new(&proof));
    sw::land::then::run::go(&seen, sw::land::then::run::Mode::Asked, false);
    assert_eq!(runs(&w).len(), before + 1, "{:?}", runs(&w));
    assert_eq!(read(std::path::Path::new(&proof)), first, "its receipt stays the first one's");
    assert_eq!((task(&id).s("stage"), task(&id).at("mergeThen").i("runs")), ("done", 2));
}
