//! What moves around a yes over the board's failed check: main before it and after it, the pull request's head, the
//! branch. Only the commit it was given for merges, or that one with main merged in by the board and GitHub's checks green.
use super::*;

/// DEMO-250: approved work, main merged in by the board, its check red on that merge: it was never pushed.
fn demo_250() -> (World, String) {
    let (w, id) = reviewed("", "f.txt");
    checked_red_on_mains_merge(&w, &id);
    (w, id)
}
pub fn checked_red_on_mains_merge(w: &World, id: &str) {
    red(w);
    main_moves(w, "other.txt", "main\n");
    sw::finish::sync_job::sync_job(id, true); settle(id);
    failed(id);
    assert_ne!(head(id), pushed(w, id));
    github(w, id, json!([check("ci", "SUCCESS")]), json!([check("ci", "")]));
}
fn github_ends(w: &World, how: &str) { let mut c = w.gh.cfg.borrow().clone(); c["newer"] = json!([check("ci", how)]); w.gh_says(c); }

#[test]
fn demo_250_the_boards_own_merge_of_main_is_pushed_and_merges_once_github_is_green_on_it() {
    let (w, id) = demo_250();
    let (ran, at, old) = (checks(&w), head(&id), pushed(&w, &id));
    yes(&id).unwrap();
    let t = settle(&id);
    assert_eq!((t.s("stage"), pushed(&w, &id)), ("merging", at.clone()), "{} {}", t.s("msg"), t.at("failure"));
    assert!(t.b("checksWait") && merges(&w).is_empty(), "green on {old} says nothing of {at}: {}", t.s("msg"));
    github_ends(&w, "SUCCESS"); poll_prs();
    let t = settle(&id);
    assert_eq!(t.s("stage"), "done", "{} {}", t.s("msg"), t.at("failure"));
    let m = merges(&w);
    assert!(m.len() == 1 && m[0].contains(&at) && m[0].contains(WHY) && m[0].contains(TEST), "{m:?}");
    assert_eq!((checks(&w), t.arr("reviews").len()), (ran, 1), "the red check is not run again, the review stands");
    assert_eq!(t.at("overCheck").s("head"), at);
    assert!(t.s("msg").contains(WHY) && t.s("msg").contains(TEST), "{}", t.s("msg"));
}
#[test]
fn githubs_checks_that_never_finish_are_waited_for_again_never_merged_without() {
    let (w, id) = demo_250();
    yes(&id).unwrap(); settle(&id);
    sw::clock::set(Some(sw::clock::now())); sw::clock::advance(24 * 3_600_000);
    poll_prs();
    let t = settle(&id);
    let next = t.at("failure").s("next");
    assert_eq!((t.at("failure").s("title"), merges(&w).len()), ("GitHub's checks did not finish", 0), "{} {}", t.s("msg"), t.at("failure"));
    assert!(!next.contains("without them") && next.contains(&format!("herdr-projects approve {id} --anyway --why")), "{next}");
}
#[test]
fn a_pull_request_behind_by_more_than_mains_merge_is_refused() {
    let (w, id) = demo_250();
    git(&tree(&id), &["commit", "-q", "--allow-empty", "-m", "more"]);
    no(&w, &id, "its review passed on another commit");
}
#[test]
fn main_that_moved_since_githubs_checks_is_taken_in_and_judged_by_them_again() {
    let (w, id) = same_commit();
    main_moves(&w, "other.txt", "main\n");
    github(&w, &id, json!([check("ci", "SUCCESS")]), json!([check("ci", "")]));
    let (ran, old) = (checks(&w), head(&id));
    yes(&id).unwrap();
    let t = settle(&id);
    assert_ne!(head(&id), old);
    assert!(t.s("stage") == "merging" && merges(&w).is_empty(), "{}", t.s("msg"));
    github_ends(&w, "SUCCESS"); poll_prs();
    let t = settle(&id);
    assert_eq!((t.s("stage"), checks(&w)), ("done", ran), "{}", t.at("failure"));
    assert!(merges(&w)[0].contains(&head_before_done(&t)), "{:?}", merges(&w));
}
fn head_before_done(t: &Obj) -> String { t.at("overCheck").t("head") }
#[test]
fn main_moved_and_githubs_checks_then_fail_nothing_merges() {
    let (w, id) = same_commit();
    main_moves(&w, "other.txt", "main\n");
    github(&w, &id, json!([check("ci", "SUCCESS")]), json!([check("ci", "FAILURE")]));
    yes(&id).unwrap();
    let t = settle(&id);
    assert_eq!((t.s("stage"), merges(&w).len()), ("approval", 0), "{}", t.s("msg"));
    assert!(!t.s("msg").contains("merge it anyway"), "{}", t.s("msg"));
    let e = yes(&id).err().unwrap().msg;
    assert!(e.contains("GitHub's checks failed"), "{e}");
}
#[test]
fn main_that_conflicts_after_the_yes_ends_it() {
    let (w, id) = same_commit();
    main_moves(&w, "f.txt", "theirs\n");
    yes(&id).unwrap();
    w.script(json!({ "worker": [] }));
    let t = settle(&id);
    assert!(merges(&w).is_empty() && t.s("stage") != "done", "{}", t.s("msg"));
}
#[test]
fn a_commit_pushed_to_the_pull_request_after_the_yes_is_neither_merged_nor_overwritten() {
    for behind in [false, true] {
        let (w, id) = if behind { demo_250() } else { same_commit() };
        yes(&id).unwrap();
        let there = w.base.join("there");
        git(&w.base, &["clone", "-q", "-b", task(&id).s("branch"), &w.base.join("origin.git").display().to_string(), &there.display().to_string()]);
        git(&there, &["commit", "-q", "--allow-empty", "-m", "theirs"]); git(&there, &["push", "-q", "origin", "HEAD"]);
        let theirs = git(&there, &["rev-parse", "HEAD"]);
        git(&tree(&id), &["fetch", "-q", "origin"]); // what git knows of the branch moves too
        let t = settle(&id);
        assert!(merges(&w).is_empty() && t.s("stage") != "done", "{behind}: {}", t.s("msg"));
        assert_eq!(pushed(&w, &id), theirs, "{behind}");
    }
}
#[test]
fn work_added_after_the_yes_ends_it_and_the_check_runs_again() {
    let (w, id) = same_commit();
    let ran = checks(&w);
    yes(&id).unwrap();
    std::fs::write(tree(&id).join("f.txt"), "v2\n").unwrap();
    settle(&id);
    failed(&id);
    assert_eq!((checks(&w), merges(&w).len(), task(&id).at("overCheck")), (ran + 1, 0, &Value::Null));
}
#[test]
fn the_check_on_main_runs_after_it_never_skipped() {
    let (w, id) = same_commit();
    let ran = checks(&w);
    let mut c = w.gh.cfg.borrow().clone(); c["view"]["mergeCommit"] = json!({ "oid": git(&w.root, &["rev-parse", "HEAD"]) }); w.gh_says(c);
    yes(&id).unwrap();
    let t = settle(&id);
    assert_eq!((t.s("stage"), t.at("mainCheck").s("result"), checks(&w)), ("done", "red", ran + 1), "{}", t.at("mainCheck"));
}
/// Main declares the task's file risky after the yes: the task waits for one that knows it, and its line names the command
/// that is taken here (a plain approve is refused, its check never passed).
#[test]
fn a_task_that_became_risky_after_the_yes_waits_and_names_the_command_that_works() {
    let (w, id) = same_commit();
    github(&w, &id, json!([check("ci", "SUCCESS")]), json!([check("ci", "SUCCESS")]));
    yes(&id).unwrap();
    main_moves(&w, ".risk-paths", "f.txt\n");
    let t = settle(&id);
    assert_eq!((t.s("stage"), t.at("risk").s("class"), merges(&w).len()), ("approval", "risqué", 0), "{} {}", t.s("msg"), t.at("failure"));
    assert!(t.s("msg").contains(&sw::finish::over_check::command(&id)), "{}", t.s("msg"));
    assert!(!t.s("msg").replace(&sw::finish::over_check::command(&id), "").contains("herdr-projects approve"), "{}", t.s("msg"));
}
