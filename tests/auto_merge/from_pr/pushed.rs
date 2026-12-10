//! A commit sent to the pull request while it goes through: taken in, checked, reviewed and held to the QA again; what
//! merges is the head they saw, with that commit in it.
use super::*;
use crate::common::agents::ON_PROMPT;

fn on_prompt(f: impl FnOnce() + 'static) { ON_PROMPT.with(|c| *c.borrow_mut() = Some(Box::new(f))); }
/// One more commit of the session's, from its clone.
fn later(w: &World) -> impl FnOnce() + 'static {
    let dir = author(w);
    move || { std::fs::write(dir.join("more.txt"), "more\n").unwrap(); git(&dir, &["add", "-A"]); git(&dir, &["commit", "-qm", "more"]); git(&dir, &["push", "-q", "origin", BRANCH]); }
}
fn pass() { sw::housekeeping::poll_prs(); }

#[test]
fn during_the_review_it_is_checked_reviewed_and_held_to_the_qa_again() {
    let w = board(json!({}));
    let first = opened(&w);
    on_prompt(later(&w));
    let id = taken(&w, &[]);
    let t = until(&id, "done");
    assert_eq!(started(&w), ["r", "q", "r", "q"]);
    assert_eq!(checks(&w), 2);
    let head = t.t("reviewedHead");
    assert!(head != first && t.at("qa").s("head") == head);
    merged_at(&w, &head);
    assert_eq!(at(&w, &head, "more.txt"), "more\n");
}

#[test]
fn during_the_check_also_once_another_fetch_saw_it_nothing_of_it_is_overwritten() {
    let w = board(json!({ "merge.by": "you" }));
    opened(&w);
    // origin has the commit already, under another name: the check's first run makes it the pull request's.
    let more = pushes(&w, "more.txt", "more\n", "aside");
    let (base, root) = (w.base.display().to_string(), w.root.display().to_string());
    checked_with(&format!("echo run >> {base}/checks; test -f {base}/once || {{ touch {base}/once; git --git-dir {base}/origin.git update-ref refs/heads/{BRANCH} {more}; git -C {root} fetch -q origin; }}"));
    let id = taken(&w, &[]);
    let t = until(&id, "approval");
    assert_eq!((t.s("reviewedHead"), checks(&w)), (more.as_str(), 2));
    assert_eq!(started(&w), ["r", "q"], "the review and the QA saw it");
    assert_eq!(git(&w.base.join("origin.git"), &["rev-parse", BRANCH]).trim(), more);
}

#[test]
fn while_it_waits_for_your_yes_that_yes_does_not_cover_it() {
    let w = board(json!({}));
    declare(&w, "vm/\n");
    let first = opened(&w);
    let id = taken(&w, &[]);
    until(&id, "approval");
    later(&w)();
    approve(&id, None, false).unwrap(); // given before the board looked: it is for the head you saw
    let t = until(&id, "approval");
    assert!(merges(&w).is_empty(), "{}", gh_log(&w));
    assert!(t.s("reviewedHead") != first && t.at("qa").s("head") == t.s("reviewedHead"));
    assert_eq!(started(&w), ["r", "q", "k", "r", "q", "k"]);
    assert_eq!(at(&w, t.s("reviewedHead"), "more.txt"), "more\n");
    approve(&id, None, false).unwrap();
    merged_at(&w, until(&id, "done").s("reviewedHead"));
}

#[test]
fn the_boards_look_at_it_finds_it_while_it_waits() {
    let w = board(json!({}));
    declare(&w, "vm/\n");
    let first = opened(&w);
    let id = taken(&w, &[]);
    until(&id, "approval");
    later(&w)();
    pass();
    settle(&id);
    let t = until(&id, "approval");
    assert_ne!(t.s("reviewedHead"), first);
    assert_eq!(at(&w, t.s("reviewedHead"), "more.txt"), "more\n");
    assert_eq!(started(&w), ["r", "q", "k", "r", "q", "k"]);
}

#[test]
fn while_it_waits_for_githubs_checks_too() {
    let w = board(json!({ "merge.checks": "github" }));
    opened(&w);
    let mut v = view();
    v["statusCheckRollup"] = json!([{ "name": "ci", "status": "IN_PROGRESS" }]);
    github(&w, v.clone(), json!({}));
    let id = taken(&w, &[]);
    let t = settle(&id);
    assert!(t.b("autoMerge"), "{} {}", t.s("stage"), t.s("msg"));
    later(&w)();
    v["statusCheckRollup"] = json!([{ "name": "ci", "status": "COMPLETED", "conclusion": "SUCCESS" }]);
    github(&w, v, json!({}));
    for _ in 0..4 { pass(); settle(&id); }
    let t = until(&id, "done");
    assert_eq!(started(&w), ["r", "q", "r", "q"]);
    merged_at(&w, t.s("reviewedHead"));
    assert_eq!(at(&w, t.s("reviewedHead"), "more.txt"), "more\n");
}

#[test]
fn while_an_agent_corrects_both_are_in_what_merges() {
    let w = board(json!({}));
    opened(&w);
    w.script(json!({ "reviewer": [fails()], "worker": [fixes("vm/interventions/tck-1988-02-installation.sh")] }));
    on_prompt(later(&w));
    let id = taken(&w, &[]);
    let t = until(&id, "done");
    assert_eq!((at(&w, t.s("reviewedHead"), "more.txt"), at(&w, t.s("reviewedHead"), "vm/interventions/tck-1988-02-installation.sh")), ("more\n".to_string(), "2\n".to_string()));
    merged_at(&w, t.s("reviewedHead"));
}

#[test]
fn one_that_conflicts_with_the_correction_merges_nothing_and_says_so() {
    let w = board(json!({}));
    opened(&w);
    w.script(json!({ "reviewer": [fails()], "worker": [fixes("vm/interventions/tck-1988-02-installation.sh")] }));
    let dir = author(&w);
    on_prompt(move || { std::fs::write(dir.join("vm/interventions/tck-1988-02-installation.sh"), "3\n").unwrap(); git(&dir, &["commit", "-qam", "other"]); git(&dir, &["push", "-q", "origin", BRANCH]); });
    let id = taken(&w, &[]);
    let t = until(&id, "failed");
    assert!(t.s("msg").contains("pushed"), "{}", t.s("msg"));
    assert!(merges(&w).is_empty());
    assert_eq!(at(&w, BRANCH, "vm/interventions/tck-1988-02-installation.sh"), "3\n", "what was sent to it is still there");
}

/// Every way an approved pull request comes back through the finish line before it merges: main moved, cleanly or not.
#[test]
fn a_yes_given_before_never_covers_it_also_when_main_moves_at_the_same_time() {
    for (by, conflict) in [("itself", false), ("itself", true), ("you", false), ("you", true)] {
        let w = board(json!({ "merge.by": by }));
        if by == "itself" { declare(&w, "vm/\n"); }
        let first = opened(&w);
        let id = taken(&w, &[]);
        assert_eq!(until(&id, "approval").s("reviewedHead"), first);
        let file = if conflict { "vm/check.sh" } else { "other.txt" };
        std::fs::create_dir_all(w.root.join("vm")).unwrap();
        std::fs::write(w.root.join(file), "main\n").unwrap();
        git(&w.root, &["add", "-A"]); git(&w.root, &["commit", "-qm", "main moved"]); git(&w.root, &["push", "-q", "origin", "main"]);
        later(&w)();
        approve(&id, None, false).unwrap();
        let mut t = settle(&id);
        for _ in 0..6 { t = settle(&id); }
        assert!(merges(&w).is_empty(), "{by} {conflict}: {}", gh_log(&w));
        assert!(!t.b("mergeIntent") || t.s("stage") == "failed" || t.s("stage") == "approval", "{by} {conflict}: {}", t.s("stage"));
        if conflict { continue; } // it waits: no agent has started on it
        assert_eq!(t.s("stage"), "approval", "{by}: {}", t.s("msg"));
        assert_eq!(at(&w, t.s("reviewedHead"), "more.txt"), "more\n");
        approve(&id, None, false).unwrap();
        merged_at(&w, until(&id, "done").s("reviewedHead"));
    }
}

/// Waiting for your yes on a risky pull request; `then` happens; your yes, and where that leaves it.
fn yes_after(then: impl FnOnce(&World, &Obj)) -> (World, String, String, Obj) {
    let w = board(json!({}));
    declare(&w, "vm/\n");
    let first = opened(&w);
    let id = taken(&w, &[]);
    let t = until(&id, "approval");
    then(&w, &t);
    approve(&id, None, false).unwrap();
    let mut t = settle(&id);
    for _ in 0..6 { t = settle(&id); }
    (w, id, first, t)
}
fn main_moves(w: &World) { std::fs::write(w.root.join("other.txt"), "main\n").unwrap(); git(&w.root, &["add", "-A"]); git(&w.root, &["commit", "-qm", "main moved"]); git(&w.root, &["push", "-q", "origin", "main"]); }
fn asks_again((w, id, first, t): (World, String, String, Obj)) {
    assert!(merges(&w).is_empty(), "{}", gh_log(&w));
    assert_eq!(t.s("stage"), "approval", "{}", t.s("msg"));
    assert!(t.s("reviewedHead") != first && t.at("qa").s("head") == t.s("reviewedHead"));
    approve(&id, None, false).unwrap();
    merged_at(&w, until(&id, "done").s("reviewedHead"));
}
#[test]
fn review62_main_advance_does_not_approve_a_new_pull_request_head() { asks_again(yes_after(|w, _| { main_moves(w); later(w)(); })); }
#[test]
fn a_yes_is_for_the_exact_head_main_alone_moves() { asks_again(yes_after(|w, _| main_moves(w))); }
#[test]
fn a_yes_is_for_the_exact_head_a_commit_made_in_the_worktree() {
    asks_again(yes_after(|_, t| { let d = PathBuf::from(t.s("worktree")); std::fs::write(d.join("here.txt"), "x\n").unwrap(); git(&d, &["add", "-A"]); git(&d, &["commit", "-qm", "here"]); }));
}
#[test]
fn a_yes_for_the_head_that_stands_merges_it() { let (w, _, first, t) = yes_after(|_, _| ()); assert_eq!(t.s("stage"), "done"); merged_at(&w, &first); }
