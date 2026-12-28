//! What moves around a yes over the board's failed check: main before it and after it, the pull request's head, the
//! branch. Only the commit it was given for merges, or that one with main merged in by the board and GitHub's checks green.
use super::*;

fn github_ends(w: &World, how: &str) { let mut c = w.gh.cfg.borrow().clone(); c["newer"] = json!([check("ci", how)]); w.gh_says(c); }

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
    for behind in [false] {
        let (w, id) = same_commit();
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
