//! The after-merge step (`merge.then`, docs/merge-then.md): a task whose work touches its paths is done only once its
//! commands give done, after the check on main, on the merge's commit; each exit code does what the repo's file says;
//! a task queued after it waits until then; it runs again by `merge-then <id>` and by itself after another task's step
//! of the repo passed; and only the repo's own file sets it.
use crate::common;
use common::*;
use serde_json::{json, Value};
use sw::actions::finish_line;
use sw::json::*;

/// Each run is noted beside the repo, with the commit and the task it ran for; it exits with the code in `code`.
const STEP: &str = "echo \"$HERDR_PROJECTS_ID $HERDR_PROJECTS_COMMIT $(git rev-parse HEAD)\" >> \"$HERDR_PROJECTS_REPO/../then.log\"; echo receipt-out; echo \"run: sudo thing appliquer $HERDR_PROJECTS_COMMIT\" >&2; exit $(cat \"$HERDR_PROJECTS_REPO/../code\" 2>/dev/null || echo 0)";
fn step(more: Value) -> Value {
    let mut s = json!({ "commands": [STEP], "paths": ["f.txt"], "codes": { "10": "agent", "11": "notify", "12": "wait" } });
    for (k, v) in more.as_object().unwrap() { s[k] = v.clone(); }
    s
}
fn world_of(then: Value, mine: Value) -> World {
    let mut s = json!({ "review.when": "never", "board.notify": "tell-me" });
    for (k, v) in mine.as_object().unwrap() { s[k] = v.clone(); }
    world_with(Opts { repo: true, settings: s, repo_settings: Some(json!({ "merge.then": then })), ..Default::default() })
}
fn code(w: &World, c: i32) { std::fs::write(w.base.join("code"), c.to_string()).unwrap(); }
fn runs(w: &World) -> Vec<String> { read(&w.base.join("then.log")).lines().map(String::from).collect() }
/// Every job run until nothing moves, the housekeeping pass after each (it starts the tasks queued after others), with
/// what `board.notify` was told kept: each one's environment.
fn drive(ids: &[&str]) -> Vec<Vec<String>> {
    let told = std::cell::RefCell::new(vec![]);
    for _ in 0..12 {
        flush();
        sw::runner::drain_jobs(&|job, id, extra| if job == "notify" { told.borrow_mut().push(extra.to_vec()) } else { sw::jobs::run_job(job, id, extra); flush(); });
        for id in ids { let t = task(id); if t.at("link").b("pane") { sw::hook::on_pane(&sw::herdr::cli::current_socket(), t.at("link").s("pane")); } }
        if sw::runner::JOBS.with(|j| j.borrow().is_empty()) { break; }
    }
    told.into_inner()
}
fn merge(id: &str, also: &[&str]) -> Vec<Vec<String>> { finish_line::approve(id, None, false).unwrap(); let mut all = vec![id]; all.extend(also); drive(&all) }
fn title(e: &[String]) -> String { e.iter().find_map(|x| x.strip_prefix("HERDR_PROJECTS_TITLE=")).unwrap_or("").to_string() }
fn event(e: &[String]) -> String { e.iter().find_map(|x| x.strip_prefix("HERDR_PROJECTS_EVENT=")).unwrap_or("").to_string() }
fn about<'a>(all: &'a [Vec<String>], id: &str) -> Vec<&'a Vec<String>> { all.iter().filter(|e| e.contains(&format!("HERDR_PROJECTS_ID={id}"))).collect() }
/// A task queued after `first`, in a second repo of the board.
fn after(w: &World, first: &str) -> String {
    let other = crate::after::other_repo(w);
    crate::after::run(&["add", "Use it", "--repo", &other.display().to_string(), "--after", first, "--delegate"]).unwrap();
    "other/1".to_string()
}
/// In doubt the step is never skipped, and it never runs twice at once.
mod doubt;

fn started(id: &str) -> bool { !["after", "todo"].contains(&task(id).s("stage")) }

#[test]
fn a_task_queued_after_one_whose_step_fails_does_not_start_and_starts_once_it_passes() {
    let w = world_of(step(json!({})), json!({}));
    let first = to_approval(&w, "Migration");
    let next = after(&w, &first);
    code(&w, 11);
    let told = merge(&first, &[&next]);
    let t = task(&first);
    assert_eq!((t.s("stage"), t.at("mergeThen").s("state")), ("failed", "failed"), "{}", t.at("failure"));
    assert!(t.b("mergeCommit"), "its work merged");
    sw::housekeeping::housekeeping(&w.socket, sw::housekeeping::Force::Yes);
    assert!(!started(&next), "{}", task(&next).s("stage"));
    assert_eq!(about(&told, &first).len(), 1, "{told:?}");
    // Run again, it passes: the task is done and the one after it starts.
    code(&w, 0);
    let said = finish_line_said(&first);
    assert!(said.contains("runs again"), "{said}");
    drive(&[&first, &next]);
    assert_eq!((task(&first).s("stage"), task(&first).at("mergeThen").s("state")), ("done", "done"));
    sw::housekeeping::housekeeping(&w.socket, sw::housekeeping::Force::Yes);
    assert!(started(&next), "{}", task(&next).s("stage"));
}
fn finish_line_said(id: &str) -> String { sw::land::then::again::merge_then(id).unwrap().msg }

#[test]
fn code_zero_is_done_after_the_check_on_main_on_the_merge_commit_in_a_clean_worktree() {
    let w = world_of(step(json!({})), json!({ "check.command": "echo main >> \"$HERDR_PROJECTS_REPO/../then.log\"" }));
    let first = to_approval(&w, "Migration");
    let next = after(&w, &first);
    let before = runs(&w).len();
    let told = merge(&first, &[&next]);
    let t = task(&first);
    assert_eq!((t.s("stage"), t.at("mergeThen").s("state"), t.at("mergeThen").i("runs")), ("done", "done", 1));
    let commit = t.t("mergeCommit");
    let log = runs(&w)[before..before + 2].to_vec(); // then the task after it, in its own repo, runs its own check
    assert_eq!(log, vec!["main".to_string(), format!("{first} {commit} {commit}")], "after the check on main, on the merge's commit");
    assert!(about(&told, &first).is_empty(), "{told:?}");
    // Its proof: the output and the receipt, and a file that says what ran.
    let proof: Value = serde_json::from_str(&read(std::path::Path::new(t.at("mergeThen").s("proof")))).unwrap();
    assert_eq!((proof.s("result"), proof.s("commit"), proof.s("task")), ("done", commit.as_str(), first.as_str()));
    assert_eq!(read(std::path::Path::new(proof.at("commands")[0].s("stdout"))).trim(), "receipt-out");
    assert!(!sw::store::files::data_dir().join("merge-then/proj").exists(), "its worktree is gone");
    sw::housekeeping::housekeeping(&w.socket, sw::housekeeping::Force::Yes);
    assert!(started(&next));
}

#[test]
fn the_agent_code_sends_the_output_back_to_its_agent_and_tells_nobody() {
    let w = world_of(step(json!({})), json!({}));
    // Its second round is at work on the fix when the test looks.
    w.script(json!({ "worker": [{ "files": { "f.txt": "v1\n" }, "commit": "v1", "note": "Did v1." }, { "status": "working" }] }));
    let first = to_approval(&w, "Migration");
    let counts = (task(&first).i("checkFails"), task(&first).i("reviewRounds"));
    code(&w, 10);
    let told = merge(&first, &[]);
    let t = task(&first);
    assert_eq!(t.at("mergeThen").s("state"), "failed");
    assert_ne!(t.s("stage"), "done");
    assert!(about(&told, &first).is_empty(), "nobody is told: {told:?}");
    let pane = t.at("link").t("pane");
    let said = prompts(&w, &pane).join("\n");
    assert!(said.contains("The after-merge step failed") && said.contains("run: sudo thing appliquer"), "{said}");
    assert_eq!((t.i("checkFails"), t.i("reviewRounds")), counts, "no count starts again");
}

#[test]
fn the_notify_code_fails_with_the_proof_told_and_the_wait_code_waits_for_you_under_irreversible() {
    let w = world_of(step(json!({})), json!({}));
    let first = to_approval(&w, "Migration");
    code(&w, 11);
    let told = merge(&first, &[]);
    let t = task(&first);
    assert_eq!(t.s("stage"), "failed");
    assert!(t.at("failure").s("detail").contains("receipt-out") && t.at("failure").s("detail").contains("Proof: "), "{}", t.at("failure"));
    let mine = about(&told, &first);
    assert_eq!(mine.len(), 1, "{told:?}");
    assert_eq!(event(mine[0]), "failed");
    assert!(title(mine[0]).contains("(code 11)") && title(mine[0]).contains("merge-then proj/1") && title(mine[0]).contains("proof.json"), "{}", title(mine[0]));
    // Run again, it waits for you: the board sets the motif, and tells the command it printed.
    code(&w, 12);
    sw::land::then::again::merge_then(&first).unwrap();
    let told = drive(&[&first]);
    let t = task(&first);
    assert_eq!((t.s("stage"), t.s("kind"), t.at("blocked").s("motif"), t.at("blocked").s("by")), ("asks", "permission", "irreversible", "board"));
    assert!(t.s("msg").contains("run: sudo thing appliquer"), "{}", t.s("msg"));
    let mine = about(&told, &first);
    assert_eq!(mine.len(), 1, "{told:?}");
    assert_eq!(event(mine[0]), "needs you");
    assert!(title(mine[0]).contains("run: sudo thing appliquer"), "{}", title(mine[0]));
    assert_eq!(t.at("mergeThen").i("runs"), 2, "two runs, none started again from 0");
}

#[test]
fn of_two_commands_the_second_runs_only_once_the_first_gave_done() {
    let w = world_of(step(json!({ "commands": [STEP, "echo second >> \"$HERDR_PROJECTS_REPO/../then.log\""] })), json!({}));
    let first = to_approval(&w, "Migration");
    code(&w, 11);
    merge(&first, &[]);
    assert!(!runs(&w).iter().any(|l| l == "second"), "{:?}", runs(&w));
    code(&w, 0);
    sw::land::then::again::merge_then(&first).unwrap();
    drive(&[&first]);
    assert_eq!(runs(&w).last().map(String::as_str), Some("second"));
    assert_eq!(task(&first).s("stage"), "done");
}

#[test]
fn a_red_main_holds_the_step_only_when_the_setting_says_stop() {
    let red = json!({ "check.command": "git symbolic-ref -q HEAD" });
    let w = world_of(step(json!({})), red.clone());
    let first = to_approval(&w, "Migration");
    merge(&first, &[]);
    assert_eq!(task(&first).s("stage"), "done", "main red: the step ran all the same");
    assert_eq!(runs(&w).len(), 1);
    drop(w);
    let w = world_of(step(json!({ "mainRed": "stop" })), red);
    let first = to_approval(&w, "Migration");
    merge(&first, &[]);
    let t = task(&first);
    assert_eq!((t.s("stage"), t.at("mergeThen").s("state")), ("failed", "failed"));
    assert!(t.at("failure").s("detail").contains("main rouge"), "{}", t.at("failure"));
    assert!(runs(&w).is_empty());
}

#[test]
fn a_task_that_touches_none_of_its_paths_is_done_at_the_merge_while_another_waits_on_its_step() {
    let w = world_of(step(json!({})), json!({}));
    let first = to_approval(&w, "Migration");
    code(&w, 12);
    merge(&first, &[]);
    assert_eq!(task(&first).s("stage"), "asks");
    let ran = runs(&w).len();
    w.script(json!({ "worker": [{ "files": { "g.txt": "v2\n" }, "commit": "v2", "note": "Did v2." }] }));
    let other = to_approval(&w, "Code");
    code(&w, 0);
    merge(&other, &[]);
    let o = task(&other);
    assert_eq!((o.s("stage"), o.at("mergeThen").is_null()), ("done", true));
    assert_eq!(runs(&w).len(), ran, "no step ran, and the waiting one was not run again");
    assert_eq!(task(&first).s("stage"), "asks");
}

#[test]
fn a_waiting_step_is_done_once_another_step_of_the_repo_passed_and_the_task_after_it_starts() {
    let w = world_of(step(json!({})), json!({}));
    let first = to_approval(&w, "Destructive");
    let next = after(&w, &first);
    code(&w, 12);
    merge(&first, &[&next]);
    assert_eq!(task(&first).s("stage"), "asks");
    let counts = (task(&first).i("checkFails"), task(&first).i("reviewRounds"));
    // A run by itself that does not pass changes nothing and tells nobody.
    w.script(json!({ "worker": [{ "files": { "f.txt": "v2\n" }, "commit": "v2", "note": "Did v2." }] }));
    let second = to_approval(&w, "Next migration");
    code(&w, 0);
    let told = merge(&second, &[&first, &next]);
    assert_eq!(task(&second).s("stage"), "done");
    let t = task(&first);
    assert_eq!((t.s("stage"), t.at("mergeThen").s("state"), t.at("blocked").is_null()), ("done", "done", true));
    assert_eq!((t.i("checkFails"), t.i("reviewRounds")), counts);
    assert!(about(&told, &first).is_empty(), "{told:?}");
    sw::housekeeping::housekeeping(&w.socket, sw::housekeeping::Force::Yes);
    assert!(started(&next));
}

#[test]
fn only_the_repo_s_own_file_sets_it_and_a_session_cannot() {
    let w = world_of(step(json!({})), json!({}));
    let scope = sw::store::settings::lookup::Scope::you();
    let e = sw::store::settings::change::set_value("merge.then", &json!("none"), &scope).unwrap_err().msg;
    assert!(e.contains("only in the repo's own .herdr-projects.json"), "{e}");
    sw::who_speaks::set_terminal(Some(false));
    let e = crate::after::run(&["set", "merge.then", "none", "--repo", "proj"]).unwrap_err();
    sw::who_speaks::set_terminal(Some(true));
    assert!(e.contains("only in the repo's own .herdr-projects.json"), "{e}");
    let id = w.add("x");
    assert!(sw::store::settings::change::unset_value("merge.then", &sw::store::settings::lookup::Scope::task(&task(&id))).is_err());
    // Without it in the file, a merge is done as ever.
    drop(w);
    let w = world_with(Opts { repo: true, settings: json!({ "review.when": "never" }), ..Default::default() });
    let id = to_approval(&w, "Work");
    merge(&id, &[]);
    assert_eq!((task(&id).s("stage"), task(&id).at("mergeThen").is_null()), ("done", true));
}

#[test]
fn a_round_sent_back_that_lands_nothing_runs_the_step_again_and_past_review_rounds_it_is_yours() {
    let w = world_of(step(json!({})), json!({ "review.rounds": 1 }));
    w.script(json!({ "worker": [{ "files": { "f.txt": "v1\n" }, "commit": "v1", "note": "Did v1." }, { "note": "Nothing of mine to change." }] }));
    let first = to_approval(&w, "Migration");
    code(&w, 10);
    let told = merge(&first, &[]);
    let t = task(&first);
    assert_eq!((t.s("stage"), t.at("mergeThen").s("state"), t.at("mergeThen").i("runs"), t.at("mergeThen").i("sent")), ("failed", "failed", 2, 1), "{}", t.s("msg"));
    let mine = about(&told, &first);
    assert_eq!(mine.len(), 1, "{told:?}");
    assert!(title(mine[0]).contains("(code 10)") && title(mine[0]).contains("review.rounds"), "{}", title(mine[0]));
}


