//! The check on main after a merge: red, `board.notify` gets one line with the `git revert`, and the board undoes
//! nothing; green, nothing; not run, that is said; the repo's other tasks go on meanwhile, and its checks take turns.
use crate::common;
use common::*;
use serde_json::{json, Value};
use std::path::Path;
use sw::actions::finish_line;
use sw::json::*;
use sw::land::main_check::main_check_job;

mod fast_forward;
mod skipped;

/// Passes in a task's worktree (its branch is checked out there) and fails on the commit of main, checked out alone.
const RED_ON_MAIN: &str = "echo run >> \"$HERDR_PROJECTS_REPO/../checks.log\"; git symbolic-ref -q HEAD";
const GREEN: &str = "echo run >> \"$HERDR_PROJECTS_REPO/../checks.log\"";
fn world_of(settings: Value, origin: bool) -> World {
    let mut s = json!({ "review.when": "never", "board.notify": "tell-me" });
    for (k, v) in settings.as_object().unwrap() { s[k] = v.clone(); }
    world_with(Opts { repo: true, origin, settings: s, ..Default::default() })
}
fn checks(w: &World) -> usize { read(&w.base.join("checks.log")).lines().count() }
/// The events of this area among the jobs, taken off them: each one's environment.
fn told() -> Vec<Vec<String>> {
    sw::runner::JOBS.with(|j| { let (mine, rest): (Vec<_>, Vec<_>) = j.borrow_mut().drain(..).partition(|(job, _, e)| job == "notify" && e.iter().any(|x| x.starts_with("HERDR_PROJECTS_EVENT=") && (x.ends_with(" rouge") || x.ends_with(" non contrôlé")))); *j.borrow_mut() = rest; mine.into_iter().map(|(_, _, e)| e).collect() })
}
/// The checks of main asked for and not run yet, taken off the jobs: (task, commit).
fn asked() -> Vec<(String, Vec<String>)> {
    sw::runner::JOBS.with(|j| { let (mine, rest): (Vec<_>, Vec<_>) = j.borrow_mut().drain(..).partition(|(job, _, _)| job == "maincheck"); *j.borrow_mut() = rest; mine.into_iter().map(|(_, id, e)| (id, e)).collect() })
}
/// Approve it and take it to its end, its check on main kept for later: (task, commit).
fn merge_keeping(id: &str) -> Vec<(String, Vec<String>)> {
    finish_line::approve(id, None, false).unwrap();
    let kept = std::cell::RefCell::new(vec![]);
    for _ in 0..6 { sw::runner::drain_jobs(&|job, id, extra| if job == "maincheck" { kept.borrow_mut().push((id.to_string(), extra.to_vec())) } else { sw::jobs::run_job(job, id, extra); flush(); }); }
    // A repo's file that cannot be read at all holds the task for its after-merge step, in doubt (then/decide.rs).
    assert!(["done", "aftermerge"].contains(&task(id).s("stage")), "{}", task(id).at("failure"));
    kept.into_inner()
}
fn run_all(id: &str, extra: &[String]) -> Vec<Vec<String>> { main_check_job(id, extra); told() }
/// As asked for a merge into main that names nothing but its commit.
fn run(_: &World, id: &str, commit: &str) -> Vec<Vec<String>> { run_all(id, &[commit.to_string(), "main".into()]) }
fn title(e: &[String]) -> &str { e.iter().find_map(|x| x.strip_prefix("HERDR_PROJECTS_TITLE=")).unwrap() }
fn state(w: &World) -> (String, String, String) { (git(&w.root, &["rev-parse", "main"]), git(&w.root, &["status", "--porcelain"]), git(&w.root, &["worktree", "list"])) }

#[test]
fn a_merge_whose_commit_fails_the_check_tells_the_revert_once_and_the_board_leaves_main_and_the_task_as_they_are() {
    let w = world_of(json!({ "check.command": RED_ON_MAIN }), false);
    let id = to_approval(&w, "Work");
    let kept = merge_keeping(&id);
    let commit = task(&id).t("mergeCommit");
    assert_eq!((kept.len(), kept[0].1[0].as_str(), kept[0].1[1].as_str()), (1, commit.as_str(), "main"));
    let (before, was) = (state(&w), task(&id));
    let all = run_all(&id, &kept[0].1);
    assert_eq!(all, vec![vec![format!("HERDR_PROJECTS_ID={id}"), format!("HERDR_PROJECTS_TITLE=main rouge : proj, commit {commit} : git revert {commit}"), "HERDR_PROJECTS_EVENT=main rouge".to_string()]]);
    assert_eq!(state(&w), before, "main, the checkout and the worktrees");
    assert_eq!({ let mut t = task(&id); t.shift_remove("mainCheck"); t }, was, "the task is not opened again");
    assert!(!sw::store::files::data_dir().join("main-checks/proj").exists());
    // The command as told undoes it.
    git(&w.root, &["revert", "--no-edit", &commit]);
    assert!(!w.root.join("f.txt").exists());
}

#[test]
fn a_green_merge_tells_nothing_and_a_repo_without_a_check_neither() {
    let w = world_of(json!({ "check.command": GREEN }), false);
    let id = to_approval(&w, "Work");
    let ran = checks(&w);
    let kept = merge_keeping(&id);
    assert_eq!(run(&w, &id, &kept[0].1[0]), Vec::<Vec<String>>::new());
    assert_eq!(checks(&w), ran + 1, "it ran on the merge");
    drop(w);
    let w = world_of(json!({}), false);
    let id = to_approval(&w, "Work");
    let kept = merge_keeping(&id);
    assert!(run_all(&id, &kept[0].1).is_empty());
    assert!(run(&w, &id, "").is_empty());
}

#[test]
fn the_job_the_board_starts_runs_it_set_up_like_a_task_s_worktree_on_the_merged_files() {
    let w = world_of(json!({ "check.command": "test -f made && test -f .env && test -f f.txt", "workspace.setup": "touch made", "workspace.include": [".env"], "workspace.teardown": "echo gone >> \"$HERDR_PROJECTS_REPO/../down.log\"" }), false);
    std::fs::write(w.root.join(".git/info/exclude"), ".env\nmade\n").unwrap();
    std::fs::write(w.root.join(".env"), "x\n").unwrap();
    let id = to_approval(&w, "Work");
    let kept = merge_keeping(&id);
    let downs = read(&w.base.join("down.log")).lines().count();
    sw::jobs::run_job("maincheck", &id, &kept[0].1.clone());
    assert_eq!(told(), Vec::<Vec<String>>::new());
    assert_eq!(read(&w.base.join("down.log")).lines().count(), downs + 1);
}

#[test]
fn a_check_that_could_not_be_run_is_told_never_taken_for_green() {
    let w = world_of(json!({ "check.command": GREEN }), false);
    let id = to_approval(&w, "Work");
    let commit = merge_keeping(&id)[0].1[0].clone();
    let ran = checks(&w);
    for (bad, words) in [("", "commit de fusion inconnu"), ("not-a-commit", "not-a-commit"), ("HEAD", "HEAD"), ("main", "main"), (&commit[..10], "pas un commit complet"), ("1111111111111111111111111111111111111111", "1111111")] {
        let all = run(&w, &id, bad);
        assert_eq!(all.len(), 1, "{bad}");
        assert!(title(&all[0]).starts_with("main non contrôlé : proj, ") && title(&all[0]).contains(words) && !title(&all[0]).contains("git revert"), "{all:?}");
    }
    sw::store::settings::change::set_value("workspace.setup", &json!("false"), &sw::store::settings::lookup::Scope::you()).unwrap();
    let all = run(&w, &id, &commit);
    assert!(title(&all[0]).contains("workspace.setup a échoué"), "{all:?}");
    assert_eq!(checks(&w), ran);
}

#[test]
fn another_task_of_the_repo_merges_while_the_check_of_the_first_waits_and_the_checks_of_a_repo_take_turns() {
    let w = world_of(json!({ "check.command": RED_ON_MAIN }), false);
    let a = to_approval(&w, "First");
    let first = merge_keeping(&a);
    // The first one's check is under way: it holds its turn in the repo, and neither the task nor the merge line.
    let turn = format!("maincheck:{}", sw::store::repos::folder_of(&a).display());
    let (go, stop) = (std::sync::mpsc::channel::<()>(), std::sync::mpsc::channel::<()>());
    let holder = std::thread::spawn({ let (turn, up, down) = (turn, go.0, stop.1); move || { let _h = sw::store::files::hold_lock(&turn, 2000).unwrap(); up.send(()).unwrap(); let _ = down.recv(); } });
    go.1.recv().unwrap();
    assert!(!sw::runner::runner_alive(&task(&a)));
    w.script(json!({ "worker": [{ "files": { "g.txt": "v2\n" }, "commit": "v2", "note": "Did v2." }] }));
    let b = to_approval(&w, "Second");
    let second = merge_keeping(&b);
    assert!(w.root.join("g.txt").exists());
    // Its own check waits for its turn: it does not start while the other one has it.
    unsafe { std::env::set_var("HERDR_PROJECTS_MAIN_TURN_MS", "0") };
    let ran = checks(&w);
    let all = run(&w, &b, &second[0].1[0]);
    unsafe { std::env::remove_var("HERDR_PROJECTS_MAIN_TURN_MS") };
    assert_eq!(checks(&w), ran);
    assert!(title(&all[0]).starts_with("main non contrôlé"), "{all:?}");
    stop.0.send(()).unwrap();
    holder.join().unwrap();
    for (id, commit) in first.iter().chain(&second) { assert!(title(&run_all(id, commit)[0]).ends_with(&format!("git revert {}", commit[0]))); }
}

#[test]
fn a_merge_commit_is_told_with_its_parent_and_a_pull_request_merged_on_github_is_checked_too() {
    let w = world_of(json!({ "check.command": RED_ON_MAIN, "merge.method": "merge" }), false);
    let id = to_approval(&w, "Work");
    let commit = merge_keeping(&id)[0].1[0].clone();
    assert!(title(&run(&w, &id, &commit)[0]).ends_with(&format!("git revert {commit} -m 1")));
    git(&w.root, &["revert", "--no-edit", &commit, "-m", "1"]);
    drop(w);
    let w = world_of(json!({ "check.command": RED_ON_MAIN }), true);
    let id = to_approval(&w, "With a PR");
    let t = task(&id);
    // GitHub's merge is made from elsewhere: this checkout has not seen its commit.
    let there = w.base.join("there");
    git(&w.base, &["clone", "-q", &w.base.join("origin.git").display().to_string(), &there.display().to_string()]);
    git(&there, &["merge", "-q", "--squash", &format!("origin/{}", t.s("branch"))]); git(&there, &["commit", "-qm", "merged"]); git(&there, &["push", "-q", "origin", "main"]);
    let commit = git(Path::new(&there), &["rev-parse", "HEAD"]);
    w.gh_says(json!({ "pulls": { commit.clone(): [7] }, "view": { "state": "MERGED", "headRefOid": t.s("prHead"), "mergeCommit": { "oid": commit }, "comments": [], "reviews": [], "author": { "login": "me" } } }));
    sw::housekeeping::poll_prs();
    let all = asked();
    assert_eq!((all.len(), all[0].0.as_str(), all[0].1[0].as_str()), (1, id.as_str(), commit.as_str()));
    let main = git(&w.root, &["rev-parse", "main"]);
    assert_eq!(title(&run_all(&id, &all[0].1)[0]), format!("main rouge : proj, commit {commit} : git revert {commit}"));
    assert_eq!((git(&w.root, &["rev-parse", "main"]), git(&there, &["ls-remote", "origin", "refs/heads/main"]).split('\t').next().unwrap().to_string()), (main, commit));
    // Seen again, it is not asked for again.
    sw::housekeeping::poll_prs();
    assert!(asked().is_empty());
}

#[test]
fn a_merge_through_the_pull_request_and_a_push_to_a_named_branch_are_checked_and_told_by_the_branch_they_landed_on() {
    let w = world_of(json!({ "check.command": RED_ON_MAIN }), true);
    let id = to_approval(&w, "With a PR");
    let t = task(&id);
    w.gh_says(json!({ "head": t.s("prHead"), "view": { "state": "OPEN", "headRefOid": t.s("prHead"), "mergeCommit": { "oid": "abc" }, "statusCheckRollup": [], "comments": [], "reviews": [], "author": { "login": "me" } } }));
    let kept = merge_keeping(&id);
    assert_eq!((kept.len(), &kept[0].1[..2]), (1, &["abc".to_string(), "main".to_string()][..]));
    drop(w);
    let w = world_of(json!({ "check.command": RED_ON_MAIN, "merge.pr": false, "workspace.from": "develop" }), true);
    git(&w.root, &["push", "-q", "origin", "main:develop"]);
    let id = to_approval(&w, "Onto develop");
    let kept = merge_keeping(&id);
    assert_eq!((kept.len(), kept[0].1[0].clone()), (1, task(&id).t("mergeCommit")));
    let all = run_all(&id, &kept[0].1);
    assert_eq!(title(&all[0]), format!("develop rouge : proj, commit {0} : git revert {0}", kept[0].1[0]));
    assert_eq!(all[0][2], "HERDR_PROJECTS_EVENT=develop rouge", "main is green");
}

/// Two commits, the first of which is the one at fault.
fn two_commits(w: &World) -> String {
    w.script(json!({ "worker": [{ "files": { "a1.txt": "fails\n" }, "commit": "first", "note": "Did it." }] }));
    let id = w.add("Two");
    delegate(&id);
    assert_eq!(settle(&id).s("stage"), "approval");
    let t = task(&id);
    let tree = Path::new(t.s("worktree"));
    std::fs::write(tree.join("b1.txt"), "fine\n").unwrap();
    git(tree, &["add", "-A"]); git(tree, &["commit", "-qm", "second"]);
    let head = git(tree, &["rev-parse", "HEAD"]);
    sw::store::tasks::patch(&id, |t| { for k in ["prHead", "reviewedHead"] { if t.b(k) { t.put(k, head.clone()); } } }).unwrap();
    id
}
const FAULT: &str = "case \"$PWD\" in */main-checks/*) test ! -f a1.txt;; esac";
/// Run the command as told, in `at`: what is left of the two commits.
fn undo(at: &Path, all: &[Vec<String>]) -> (bool, bool) {
    let cmd = title(&all[0]).rsplit(" : ").next().unwrap().to_string();
    let a: Vec<&str> = cmd.split(' ').skip(1).collect();
    git(at, &[&a[..], &["--no-edit"][..]].concat());
    (at.join("a1.txt").exists(), at.join("b1.txt").exists())
}

#[test]
fn after_a_rebase_of_several_commits_the_command_told_undoes_all_of_them() {
    // Landed by the board, into the checkout.
    let w = world_of(json!({ "check.command": FAULT, "merge.method": "rebase" }), false);
    let id = two_commits(&w);
    let kept = merge_keeping(&id);
    let all = run_all(&id, &kept[0].1);
    assert_eq!(undo(&w.root, &all), (false, false), "{all:?}");
    drop(w);
    // Pushed to a named branch.
    let w = world_of(json!({ "check.command": FAULT, "merge.method": "rebase", "merge.pr": false, "workspace.from": "develop" }), true);
    git(&w.root, &["push", "-q", "origin", "main:develop"]);
    let id = two_commits(&w);
    let kept = merge_keeping(&id);
    let all = run_all(&id, &kept[0].1);
    git(&w.root, &["fetch", "-q"]); git(&w.root, &["checkout", "-q", "--detach", "origin/develop"]);
    assert_eq!(undo(&w.root, &all), (false, false), "{all:?}");
    drop(w);
    // On GitHub, which says which commits came with the pull request: rebased (one retitled), and squashed in the words
    // of the second right above a commit of someone else's in the words of the first.
    for how in ["rebase", "retitled", "squash", "unsure"] {
        let w = world_of(json!({ "check.command": FAULT }), true);
        let id = two_commits(&w);
        let t = task(&id);
        let there = w.base.join("there");
        git(&w.base, &["clone", "-q", &w.base.join("origin.git").display().to_string(), &there.display().to_string()]);
        git(&there, &["fetch", "-q", &w.root.display().to_string(), t.s("branch")]);
        let (when, head) = (|c: &str| git(&there, &["log", "-1", "--format=%aI", c]), git(&w.root, &["rev-parse", t.s("branch")]));
        std::fs::write(there.join("z.txt"), "z\n").unwrap(); git(&there, &["add", "-A"]);
        git(&there, &["commit", "-q", "-m", "first", "--date", &when("FETCH_HEAD~1")]);
        if how == "squash" { git(&there, &["merge", "-q", "--squash", "FETCH_HEAD"]); git(&there, &["commit", "-q", "-m", "second", "--date", &when("FETCH_HEAD")]); }
        else { git(&there, &["cherry-pick", "HEAD..FETCH_HEAD"]); }
        if how == "retitled" { git(&there, &["commit", "-q", "--amend", "-m", "Another title"]); }
        git(&there, &["push", "-q", "origin", "main"]);
        let at = |c: &str| git(&there, &["rev-parse", c]);
        let commit = at("HEAD");
        let mut pulls = json!({ at("HEAD"): [7], at("HEAD~1"): if how == "squash" { json!([]) } else { json!([7]) } });
        if how != "squash" { pulls[at("HEAD~2")] = json!([6, 77]); }
        w.gh_says(json!({ "pulls": pulls, "pullsFail": how == "unsure", "view": { "state": "MERGED", "headRefOid": head, "mergeCommit": { "oid": commit }, "comments": [], "reviews": [], "author": { "login": "me" } } }));
        sw::housekeeping::poll_prs();
        let kept = asked();
        let all = run_all(&id, &kept[0].1);
        if how == "unsure" { assert!(title(&all[0]).ends_with(&format!(" : git revert {commit} (d'autres commits de la PR peuvent rester à annuler)")), "{all:?}"); continue; }
        assert_eq!(undo(&there, &all), (false, false), "{how}: {all:?}");
        assert!(there.join("z.txt").exists(), "{how}: {all:?}");
    }
}

#[test]
fn the_check_is_the_one_of_the_merged_commit_and_a_repo_file_that_cannot_be_read_is_never_green() {
    for (file, want) in [(json!({ "check.command": "test ! -f fails" }).to_string(), "main rouge : "), ("{ not json".to_string(), "main non contrôlé : "), ("[]".to_string(), "main non contrôlé : "), ("5".to_string(), "main non contrôlé : "), (json!({ "check": ["x"] }).to_string(), "main non contrôlé : "), (json!({ "check.command": null }).to_string(), "main non contrôlé : ")] {
        for before in [Some(json!({ "check.command": "true" })), None] {
            let w = world_with(Opts { repo: true, settings: json!({ "review.when": "never", "board.notify": "tell-me" }), repo_settings: before, ..Default::default() });
            w.script(json!({ "worker": [{ "files": { ".herdr-projects.json": file, "fails": "x\n" }, "commit": "stricter", "note": "Did it." }] }));
            let id = to_approval(&w, "Stricter");
            let kept = merge_keeping(&id);
            assert_eq!(task(&id).s("stage") == "aftermerge", ["{ not json", "[]", "5"].contains(&file.as_str()), "{file}");
            assert_eq!(kept.len(), 1);
            let all = run_all(&id, &kept[0].1);
            assert!(all.len() == 1 && title(&all[0]).starts_with(want), "{want}: {all:?}");
        }
    }
}

#[test]
fn two_polls_of_one_merged_pull_request_ask_for_its_check_once() {
    let w = world_of(json!({ "check.command": RED_ON_MAIN }), true);
    let id = to_approval(&w, "With a PR");
    let head = task(&id).t("prHead");
    let seen = json!({ "state": "MERGED", "headRefOid": head, "mergeCommit": { "oid": "1".repeat(40) }, "comments": [], "reviews": [], "author": { "login": "me" } });
    // The other poll runs while this one waits for GitHub's answer.
    let inside = std::rc::Rc::new(std::cell::Cell::new(false));
    let (gh, i) = (w.gh.clone(), inside.clone());
    w.gh_says(json!({ "view": seen }));
    sw::flow::git::set_fake_gh(Some(std::rc::Rc::new(move |a: &[String]| { if a.iter().any(|x| x == "view") && !i.replace(true) { sw::housekeeping::poll_prs(); } gh.run(a) })));
    sw::housekeeping::poll_prs();
    assert!(inside.get());
    assert_eq!(task(&id).s("stage"), "done");
    assert_eq!(asked().len(), 1);
}

#[test]
fn a_pull_request_is_told_by_the_branch_github_merged_it_into() {
    for poll in [true, false] {
        let w = world_of(json!({ "check.command": RED_ON_MAIN, "merge.checks": "none" }), true);
        let id = to_approval(&w, "With a PR");
        let t = task(&id);
        let view = json!({ "state": if poll { "MERGED" } else { "OPEN" }, "baseRefName": "develop", "headRefOid": t.s("prHead"), "mergeCommit": { "oid": "1".repeat(40) }, "statusCheckRollup": [], "comments": [], "reviews": [], "author": { "login": "me" } });
        w.gh_says(json!({ "head": t.s("prHead"), "view": view }));
        let kept = if poll { sw::housekeeping::poll_prs(); asked() } else { merge_keeping(&id) };
        assert_eq!(kept[0].1[1], "develop", "poll: {poll}");
        assert!(gh_log(&w).lines().any(|l| l.contains("mergeCommit") && l.contains("baseRefName")), "asked of GitHub: {}", gh_log(&w));
    }
}
