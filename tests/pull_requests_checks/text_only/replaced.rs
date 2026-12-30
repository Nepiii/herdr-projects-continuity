//! A failed run that a later run of the same workflow replaced is judged by that later run; a failure stands where the
//! job was skipped there, where the later run is of something else, and where GitHub does not say.
use super::*;
use sw::land::{readable::Run, superseded::judged};

fn of(n: i64, event: &str, status: &str, conclusion: &str) -> Run {
    Run { id: n.to_string(), path: CI.into(), status: status.into(), conclusion: conclusion.into(), url: format!("https://github.com/o/r/actions/runs/{n}"), name: "CI".into(), event: event.into(), branch: "work/1".into(), number: n, prs: "7".into() }
}
fn words(checks: &[Value], runs: &[Run]) -> Vec<String> { judged(checks, runs).iter().map(sw::land::checks::word).collect() }

#[test]
fn a_replaced_failure_is_judged_by_the_later_run() {
    let red = || of(11, "pull_request", "completed", "failure");
    let both = |c: &str| vec![job(11, "FAILURE"), job(12, c)];
    let green = || of(12, "pull_request", "completed", "success");
    assert_eq!(words(&both("SUCCESS"), &[red(), green()]), ["SUCCESS"]);
    assert_eq!(words(&both("FAILURE"), &[red(), of(12, "pull_request", "completed", "failure")]), ["FAILURE"], "its own failure counts");
    assert_eq!(words(&[job(11, "FAILURE")], &[red(), of(12, "pull_request", "queued", "")]), ["QUEUED"], "not listed yet: still to come");
    // the failure stands
    assert_eq!(words(&both("SKIPPED"), &[red(), green()]), ["FAILURE", "SKIPPED"]);
    assert_eq!(words(&[job(11, "FAILURE")], &[red(), green()]), ["FAILURE"], "not a job of the later run");
    assert_eq!(words(&both("SUCCESS"), &[red(), of(12, "push", "completed", "success")]), ["FAILURE", "SUCCESS"], "another event");
    assert_eq!(words(&both("SUCCESS"), &[of(11, "", "completed", "failure"), of(12, "", "completed", "success")]), ["FAILURE", "SUCCESS"], "GitHub does not say");
    assert_eq!(words(&[job(11, "SUCCESS"), job(12, "FAILURE")], &[of(11, "pull_request", "completed", "success"), of(12, "pull_request", "completed", "failure")]), ["SUCCESS", "FAILURE"], "the later failure counts");
    let mut other = green(); other.prs = "8".into();
    assert_eq!(words(&both("SUCCESS"), &[red(), other]), ["FAILURE", "SUCCESS"], "another pull request of the branch");
}

#[test]
fn a_token_without_the_checks_permission_sees_it_the_same_way() {
    let w = text_world(json!({}));
    let id = refused(&w, "f.txt");
    let no_checks = |runs: &[(u32, &str)]| { github(&w, runs); w.gh.cfg.borrow_mut()["noChecks"] = json!(true); };
    no_checks(&[(11, "FAILURE")]);
    let t = finishes(&w, &id, text());
    kept(&w, &t);
    assert_eq!(t.s("stage"), "merging", "{}", t.s("msg")); assert!(!merged(&w));
    no_checks(&[(11, "FAILURE"), (12, "SUCCESS")]);
    poll_prs(); let t = settle(&id);
    assert_eq!(t.s("stage"), "done", "{} {}", t.s("msg"), t.at("failure"));
}
