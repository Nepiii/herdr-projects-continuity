//! `approve --anyway --why` over the board's own failed check (docs/approve-over-check.md): DEMO-250's case merges, on GitHub's
//! green checks of the very commit that lands and with no new run of the red check; each condition missing refuses it
//! with its own words, and whatever moves after the yes is never merged on that yes.
use crate::common;
use common::pilot::cli;
use common::*;
use serde_json::{json, Value};
use std::path::PathBuf;
use sw::actions::finish_line::{approve_with, details, retry};
use sw::housekeeping::poll_prs;
use sw::json::*;
use sw::store::settings::{change::set_value, lookup::Scope};
use sw::store::tasks::set;

/// Each condition missing, refused with its own words.
mod refused;
/// What moves between the yes and the merge.
mod moved;
/// A coordinator on autopilot, in the turn its wake started.
mod autopilot;

const TEST: &str = "deux dépôts simultanés";
const WHY: &str = "Test instable sous charge, sans lien avec la tâche ; CI verte.";
/// Logs each run, and fails while the file `red` is there.
const CHECK: &str = "echo run >> \"$HERDR_PROJECTS_REPO/../checks.log\"; if [ -f \"$HERDR_PROJECTS_REPO/../red\" ]; then echo 'ok 1 - bon'; echo 'not ok 2 - deux dépôts simultanés'; echo '# fail 1'; exit 1; fi";

fn check(name: &str, conclusion: &str) -> Value { json!({ "__typename": "CheckRun", "name": name, "status": if conclusion.is_empty() { "IN_PROGRESS" } else { "COMPLETED" }, "conclusion": conclusion }) }
/// GitHub, naming the commit the branch holds at origin: the checks of the commit there now, and of a later one.
fn github(w: &World, id: &str, checks: Value, newer: Value) { github_as(w, id, checks, newer, json!({})) }
fn github_as(w: &World, id: &str, checks: Value, newer: Value, more: Value) {
    let mut v = json!({ "state": "OPEN", "mergeable": "MERGEABLE", "baseRefName": "main", "headRefOid": pushed(w, id), "statusCheckRollup": checks, "comments": [], "reviews": [], "author": { "login": "me" } });
    for (k, x) in more.as_object().unwrap() { v[k] = x.clone(); }
    w.gh_says(json!({ "origin": w.base.join("origin.git").display().to_string(), "headBranch": task(id).t("branch"), "view": v, "newer": newer }));
}
fn pushed(w: &World, id: &str) -> String { git(&w.base.join("origin.git"), &["rev-parse", &format!("refs/heads/{}", task(id).s("branch"))]) }
fn tree(id: &str) -> PathBuf { PathBuf::from(task(id).s("worktree")) }
fn head(id: &str) -> String { git(&tree(id), &["rev-parse", "HEAD"]) }
fn checks(w: &World) -> usize { read(&w.base.join("checks.log")).lines().count() }
fn merges(w: &World) -> Vec<String> { w.gh.log.borrow().iter().filter(|l| l.starts_with("pr merge")).cloned().collect() }
fn main_moves(w: &World, file: &str, text: &str) { std::fs::write(w.root.join(file), text).unwrap(); git(&w.root, &["add", "-A"]); git(&w.root, &["commit", "-qm", "main moves"]); git(&w.root, &["push", "-q", "origin", "main"]); }
fn as_coordinator<T>(f: impl FnOnce() -> T) -> T { let _co = sw::who_speaks::from_afar("coordinator"); f() }
fn yes(id: &str) -> sw::err::Res<sw::actions::shared::Said> { as_coordinator(|| approve_with(id, None, true, WHY)) }
#[track_caller]
fn no(w: &World, id: &str, words: &str) {
    let (before, ran) = (task(id), checks(w));
    let e = yes(id).err().unwrap_or_else(|| panic!("accepted, not refused with {words:?}")).msg;
    assert!(e.contains(words), "{words:?} not in: {e}");
    assert_eq!(task(id), before, "a refusal changes nothing");
    settle(id);
    assert_eq!((merges(w).len(), checks(w)), (0, ran));
}
/// A task whose review passed and whose pull request is open, waiting at its yes; `declared`: the paths main declares risky.
fn reviewed(declared: &str, file: &str) -> (World, String) {
    let w = world_with(Opts { repo: true, origin: true, settings: json!({ "review.when": "repos", "review.rounds": 0, "merge.by": "you", "check.command": CHECK }), ..Default::default() });
    cli(&["set", "approve.coordinator", "yes"]).unwrap();
    if !declared.is_empty() { main_moves(&w, ".risk-paths", declared); }
    let pass = json!({ "verdict": { "meets": true, "text": "Looked at it.", "findings": [] } });
    w.script(json!({ "worker": [{ "files": { file: "v1\n" }, "commit": "v1", "note": "Did v1." }], "reviewer": [pass], "qa": [{ "qa": {} }], "risk": [pass] }));
    let id = to_approval(&w, "Work");
    assert_eq!(checks(&w), 1);
    (w, id)
}
fn red(w: &World) { std::fs::write(w.base.join("red"), "").unwrap(); }
#[track_caller]
fn failed(id: &str) { let t = task(id); assert_eq!((t.s("stage"), t.at("failure").s("stage")), ("failed", "check"), "{} {}", t.s("msg"), t.at("failure")); }
/// The check fails on the very commit that was reviewed and pushed.
fn same_commit_of(w: &World, id: &str) {
    red(w);
    set(id, json!({ "stage": "failed", "failure": { "stage": "push", "title": "x", "detail": "x" } })).unwrap();
    retry(id).unwrap(); settle(id);
    failed(id);
    assert_eq!(head(id), pushed(w, id));
    github(w, id, json!([check("ci", "SUCCESS")]), json!([check("ci", "SUCCESS")]));
}
fn same_commit() -> (World, String) { let (w, id) = reviewed("", "f.txt"); same_commit_of(&w, &id); (w, id) }

#[test]
fn the_same_commit_merges_on_the_yes_with_no_new_run_of_the_red_check_and_no_new_review() {
    let (w, id) = same_commit();
    let (ran, at) = (checks(&w), head(&id));
    std::fs::remove_file(w.base.join("red")).unwrap(); // a new run would pass: none is made
    yes(&id).unwrap();
    let t = settle(&id);
    assert_eq!(t.s("stage"), "done", "{} {}", t.s("msg"), t.at("failure"));
    assert!(t.s("msg").contains(WHY) && t.s("msg").contains(TEST), "{}", t.s("msg"));
    assert_eq!(t.arr("reviews").len(), 1, "the review stands");
    let m = merges(&w);
    assert!(m.len() == 1 && m[0].contains(&at) && m[0].contains(WHY) && m[0].contains(TEST) && m[0].contains("* v1"), "{m:?}");
    let d = details(&id).unwrap();
    assert_eq!((d.at("overCheck").s("why"), d.at("overCheck").at("tests"), d.at("overCheck").s("head")), (WHY, &json!([TEST]), at.as_str()), "{}", d.at("overCheck"));
    let kept = t.arr("coordinatorApprovals").to_vec();
    assert_eq!((kept.len(), kept[0].at("anyway"), kept[0].s("why")), (1, &json!(true), WHY), "{kept:?}");
    // On main it always runs: here GitHub names no merge commit, so it is told as not run, never skipped.
    assert_eq!(checks(&w), ran);
    assert_ne!(t.at("mainCheck").s("result"), "skipped");
    assert!(sw::runner::JOBS.with(|j| j.borrow().is_empty()));
}
#[test]
fn jeans_own_yes_needs_the_same_and_plain_approve_names_the_way() {
    let (w, id) = same_commit();
    let e = approve_with(&id, None, false, "").err().unwrap().msg;
    assert!(e.contains("not waiting for an approval") && e.contains("the board's check failed") && e.contains("--anyway --why"), "{e}");
    let e = approve_with(&id, None, true, " ").err().unwrap().msg;
    assert!(e.contains("say why"), "{e}");
    approve_with(&id, None, true, WHY).unwrap();
    let t = settle(&id);
    assert_eq!((t.s("stage"), merges(&w).len(), t.arr("coordinatorApprovals").len()), ("done", 1, 0), "{}", t.at("failure"));
}
#[test]
fn a_session_stays_refused() {
    let (w, id) = same_commit();
    sw::who_speaks::set_terminal(Some(false));
    let e = approve_with(&id, None, true, WHY).err().unwrap().msg;
    sw::who_speaks::set_terminal(Some(true));
    assert!(e.contains("coordinator --project proj tell"), "{e}");
    assert_eq!((settle(&id).s("stage"), merges(&w).len()), ("failed", 0));
}
#[test]
fn a_merge_that_fails_after_the_yes_still_needs_it_and_a_retry_carries_it_on() {
    let (w, id) = same_commit();
    let ran = checks(&w);
    let mut c = w.gh.cfg.borrow().clone(); c["mergeFail"] = json!("GraphQL: something broke"); w.gh_says(c.clone());
    yes(&id).unwrap();
    let t = settle(&id);
    assert_eq!((t.s("stage"), t.b("mergeFailed")), ("approval", true), "{}", t.s("msg"));
    // Its check is still red: neither a plain yes nor `merge.by itself` lands it.
    let e = as_coordinator(|| approve_with(&id, None, false, "")).err().unwrap().msg;
    assert!(e.contains("the board's check failed") && e.contains("--anyway --why"), "{e}");
    let mut g = task(&id); g.put("mergeFailed", false); g.put("failure", Value::Null);
    assert!(!sw::finish::auto_merge::green(&g));
    c["mergeFail"] = Value::Null; w.gh_says(c);
    // A session's retry carries it on, and it stays the yes of who gave it.
    let by = task(&id).at("overCheck").at("by").clone();
    sw::who_speaks::set_terminal(Some(false));
    let r = retry(&id);
    sw::who_speaks::set_terminal(Some(true));
    r.unwrap();
    let t = settle(&id);
    assert_eq!((t.s("stage"), checks(&w), t.at("overCheck").at("by")), ("done", ran, &by), "{}", t.at("failure"));
    assert!(t.s("msg").contains(WHY), "{}", t.s("msg"));
}
