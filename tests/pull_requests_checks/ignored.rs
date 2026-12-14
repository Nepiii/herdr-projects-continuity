//! GitHub's checks a repo ignores (`merge.ignoreChecks`): a commit status that fails for a reason outside the work
//! (Vercel, its account blocked) never holds a merge, nor its wait, once named; without the setting it still refuses
//! it. An ignored check stays in the task's details, marked ignored.
use crate::common;
use super::{merged, origin, pr_world};
use common::*;
use serde_json::{json, Value};
use sw::actions::finish_line;
use sw::housekeeping::poll_prs;
use sw::json::*;
use sw::store::settings::{change::set_value, lookup::Scope};

fn ci(status: &str, conclusion: &str) -> Value { json!({ "__typename": "CheckRun", "name": "ci", "workflowName": "CI", "status": status, "conclusion": conclusion }) }
fn vercel(state: &str) -> Value { json!({ "__typename": "StatusContext", "context": "Vercel", "state": state, "targetUrl": "https://vercel.com/x" }) }
fn of(head: &str, checks: Value) -> Value { json!({ "state": "OPEN", "headRefOid": head, "statusCheckRollup": checks, "comments": [], "reviews": [], "author": { "login": "me" } }) }

#[test]
fn ci_green_and_vercel_failing_is_refused_without_the_setting() {
    let w = pr_world(json!({ "review.rounds": 0 }));
    let id = to_approval(&w, "Vercel blocked, not ignored");
    let head = task(&id).t("prHead");
    w.gh_says(json!({ "origin": origin(&w), "view": of(&head, json!([ci("COMPLETED", "SUCCESS"), vercel("FAILURE")])) }));
    finish_line::approve(&id, None, false).unwrap();
    let t = settle(&id);
    assert!(!merged(&w)); assert_eq!(t.s("stage"), "approval");
    assert_eq!(strings(t.at("prFailure").at("checks")), vec!["Vercel".to_string()]);
    let e = finish_line::approve(&id, None, false).unwrap_err().msg;
    assert!(e.contains("GitHub's checks failed on its pull request: Vercel"), "{e}");
}

#[test]
fn ci_green_and_vercel_failing_merges_once_vercel_is_ignored_for_the_repo_in_any_case() {
    let w = pr_world(json!({ "review.rounds": 0 }));
    let id = to_approval(&w, "Vercel blocked, ignored");
    set_value("merge.ignoreChecks", &json!("vercel, preview"), &Scope::repo("proj")).unwrap();
    let head = task(&id).t("prHead");
    w.gh_says(json!({ "origin": origin(&w), "view": of(&head, json!([ci("COMPLETED", "SUCCESS"), vercel("FAILURE")])) }));
    finish_line::approve(&id, None, false).unwrap();
    let t = settle(&id);
    assert_eq!(t.s("stage"), "done", "{} {}", t.s("msg"), t.at("failure")); assert!(merged(&w));
    assert!(t.at("prFailure").is_null());
}

#[test]
fn an_ignored_check_does_not_hold_the_wait_for_the_others() {
    let w = pr_world(json!({}));
    let id = to_approval(&w, "Waits for ci only");
    set_value("merge.ignoreChecks", &json!(["Vercel"]), &Scope::repo("proj")).unwrap();
    let head = task(&id).t("prHead");
    w.gh_says(json!({ "origin": origin(&w), "view": of(&head, json!([ci("IN_PROGRESS", ""), vercel("PENDING")])) }));
    finish_line::approve(&id, None, false).unwrap();
    let t = settle(&id);
    assert_eq!(t.s("stage"), "merging"); assert!(!merged(&w));
    assert_eq!(t.s("msg"), "Waiting for GitHub checks · 0 of 1 passed", "Vercel is not counted");
    assert_eq!(strings(t.at("checksWait").at("names")), vec!["ci".to_string()]);
    // ci passes, Vercel never does (still pending, then failed): the watch merges all the same
    w.gh_says(json!({ "origin": origin(&w), "view": of(&head, json!([ci("COMPLETED", "SUCCESS"), vercel("FAILURE")])) }));
    poll_prs();
    let t = settle(&id);
    assert_eq!(t.s("stage"), "done", "{} {}", t.s("msg"), t.at("failure")); assert!(merged(&w));
}

#[test]
fn an_ignored_check_stays_in_the_details_marked_ignored() {
    let w = pr_world(json!({}));
    let id = to_approval(&w, "Details of an ignored check");
    set_value("merge.ignoreChecks", &json!("Vercel"), &Scope::repo("proj")).unwrap();
    let t = task(&id);
    w.gh_says(json!({ "origin": origin(&w), "view": of(t.s("prHead"), json!([ci("COMPLETED", "SUCCESS"), vercel("FAILURE")])) }));
    let d = sw::land::readable::details(&id, t.s("pr"));
    let jobs: Vec<(String, bool)> = d.arr("jobs").iter().map(|j| (j.t("name"), j.b("ignored"))).collect();
    assert_eq!(jobs, vec![("ci".to_string(), false), ("Vercel".to_string(), true)], "{d}");
    assert_eq!(strings(finish_line::details(&id).unwrap().at("checksIgnored")), vec!["Vercel".to_string()]);
}

#[test]
fn a_failure_of_vercel_recorded_before_it_was_ignored_no_longer_stops_approve() {
    let w = pr_world(json!({ "review.rounds": 0 }));
    let id = to_approval(&w, "Vercel ignored afterwards");
    let head = task(&id).t("prHead");
    w.gh_says(json!({ "origin": origin(&w), "view": of(&head, json!([ci("COMPLETED", "SUCCESS"), vercel("FAILURE")])) }));
    finish_line::approve(&id, None, false).unwrap();
    settle(&id);
    assert!(finish_line::approve(&id, None, false).is_err(), "refused while Vercel counts");
    set_value("merge.ignoreChecks", &json!("Vercel"), &Scope::repo("proj")).unwrap();
    finish_line::approve(&id, None, false).unwrap();
    let t = settle(&id);
    assert_eq!(t.s("stage"), "done", "{} {}", t.s("msg"), t.at("failure")); assert!(merged(&w));
}
