//! Each condition of a yes over the board's failed check, missing: refused with its own words, nothing changed.
use super::*;

/// 1. The pull request.
#[test]
fn a_pull_request_that_is_closed_in_conflict_unknown_or_missing() {
    let (w, id) = same_commit();
    let green = json!([check("ci", "SUCCESS")]);
    for (more, words) in [(json!({ "state": "CLOSED" }), "is not open"), (json!({ "mergeable": "CONFLICTING" }), "conflicts with"), (json!({ "mergeable": "UNKNOWN" }), "does not say yet"), (json!({ "reviewDecision": "CHANGES_REQUESTED" }), "asked for changes")] {
        github_as(&w, &id, green.clone(), green.clone(), more);
        no(&w, &id, words);
    }
    github(&w, &id, green.clone(), green);
    set(&id, json!({ "pr": null })).unwrap();
    no(&w, &id, "no pull request");
}
#[test]
fn a_pull_request_on_another_commit_or_work_that_is_not_committed() {
    let (w, id) = same_commit();
    std::fs::write(tree(&id).join("f.txt"), "v2\n").unwrap();
    no(&w, &id, "not committed");
    // Committed and not pushed: GitHub judged another commit, and nobody reviewed this one.
    git(&tree(&id), &["commit", "-qam", "v2"]);
    no(&w, &id, "its review passed on another commit");
    git(&tree(&id), &["reset", "-q", "--hard", "HEAD~1"]);
    // Someone pushed to it.
    let there = w.base.join("there");
    git(&w.base, &["clone", "-q", "-b", task(&id).s("branch"), &w.base.join("origin.git").display().to_string(), &there.display().to_string()]);
    git(&there, &["commit", "-q", "--allow-empty", "-m", "theirs"]); git(&there, &["push", "-q", "origin", "HEAD"]);
    no(&w, &id, "its pull request is at");
}
/// 2. GitHub's checks.
#[test]
fn checks_that_are_missing_running_failed_skipped_or_unreadable() {
    let (w, id) = same_commit();
    for (list, words) in [(json!([]), "no GitHub check"), (json!([check("ci", "")]), "not all through"), (json!([check("ci", "SUCCESS"), check("e2e", "FAILURE")]), "GitHub's checks failed on it: e2e"), (json!([check("ci", "SKIPPED")]), "no GitHub check passed")] {
        github(&w, &id, list, json!([]));
        no(&w, &id, words);
    }
    // Not looked at for an ordinary merge: looked at all the same here.
    set_value("merge.checks", &json!("none"), &Scope::you()).unwrap();
    github(&w, &id, json!([check("ci", "FAILURE")]), json!([]));
    no(&w, &id, "GitHub's checks failed on it: ci");
    // Required by the branch and not listed.
    github(&w, &id, json!([check("ci", "SUCCESS")]), json!([]));
    let mut c = w.gh.cfg.borrow().clone(); c["required"] = json!(["securite"]); w.gh_says(c.clone());
    no(&w, &id, "not all through: securite");
    c["viewFail"] = json!("HTTP 502"); w.gh_says(c);
    no(&w, &id, "could not be read on GitHub");
}
#[test]
fn a_required_check_the_token_cannot_read() {
    let (w, id) = same_commit();
    github(&w, &id, json!([]), json!([]));
    let mut c = w.gh.cfg.borrow().clone();
    c["noChecks"] = json!(true); c["required"] = json!(["securite"]);
    c["runs"] = json!([[".github/workflows/ci.yml", "completed", "success", "https://github.com/o/r/actions/runs/5"]]); c["jobs"] = json!({ "5": [["ci", "completed", "success", "https://github.com/o/r/actions/runs/5/job/1"]] });
    w.gh_says(c.clone());
    no(&w, &id, "cannot read");
    c["actionsFail"] = json!(true); w.gh_says(c);
    no(&w, &id, "could not be read");
}
/// DEMO-250's pull request had Vercel red (its account blocked): left out by name, the rest decides.
#[test]
fn a_check_red_for_a_reason_outside_the_work_is_left_out_only_by_name() {
    let (w, id) = same_commit();
    let list = json!([check("ci", "SUCCESS"), { "__typename": "StatusContext", "context": "Vercel", "state": "FAILURE" }]);
    github(&w, &id, list.clone(), list);
    no(&w, &id, "merge.ignoreChecks Vercel --repo proj");
    set_value("merge.ignoreChecks", &json!(["Vercel"]), &Scope::you()).unwrap();
    yes(&id).unwrap();
    assert_eq!(settle(&id).s("stage"), "done", "{}", task(&id).at("failure"));
}
/// 3. The review.
#[test]
fn a_review_that_failed_never_ran_or_looked_at_other_work() {
    let (w, id) = same_commit();
    let was = task(&id);
    let mut rv = was.at("review").clone(); rv["pass"] = json!(false);
    let mut all = was.at("reviews").clone(); all[0]["pass"] = json!(false);
    set(&id, json!({ "review": rv, "reviews": all })).unwrap();
    no(&w, &id, "no review of it passed");
    set(&id, json!({ "review": null, "reviews": [], "reviewRound": 0 })).unwrap();
    no(&w, &id, "no review of it passed");
    set(&id, json!({ "review": was.at("review"), "reviews": was.at("reviews") })).unwrap();
    // New work, pushed, green on GitHub, that no reviewer saw.
    git(&tree(&id), &["commit", "-q", "--allow-empty", "-m", "v2"]); git(&tree(&id), &["push", "-q", "origin", "HEAD"]);
    github(&w, &id, json!([check("ci", "SUCCESS")]), json!([]));
    no(&w, &id, "its review passed on another commit");
}
/// 4. The reason.
#[test]
fn no_reason() {
    let (w, id) = same_commit();
    let e = as_coordinator(|| approve_with(&id, None, true, "  ")).err().unwrap().msg;
    assert!(e.contains("say why") && e.contains("--anyway --why"), "{e}");
    settle(&id);
    assert_eq!((task(&id).s("stage"), merges(&w).len()), ("failed", 0));
}
/// 5. A risky task keeps all its rules, and passes with them.
#[test]
fn a_risky_task_without_its_risk_review_passed_at_high_on_this_commit() {
    let (w, id) = reviewed("acme-gateway/\n", "acme-gateway/app.mjs");
    same_commit_of(&w, &id);
    let v = task(&id).at("riskReview").clone();
    assert_eq!((task(&id).at("risk").s("class"), v.at("meets"), v.s("head")), ("risqué", &json!(true), head(&id).as_str()), "{v}");
    let with = |k: &str, x: Value| { let mut r = v.clone(); r[k] = x; r };
    let finding = |c: &str| json!([{ "severity": "major", "subject": "Le point", "where": "x", "category": c, "proof": { "ran": "a", "saw": "b" } }]);
    let not = |c: &str| { let mut r = with("meets", json!(false)); r["findings"] = finding(c); r };
    for (r, words) in [(Value::Null, "no risk review on the commit"), (with("head", json!("a".repeat(40))), "no risk review on the commit"), (with("effort", json!("medium")), "below high"), (with("error", json!("timed out")), "gave no verdict"), (not("production"), "only Jean lets pass"), (not("aucune"), "--anyway over a failed check does not replace it")] {
        set(&id, json!({ "riskReview": r })).unwrap();
        no(&w, &id, words);
    }
    set(&id, json!({ "riskReview": v })).unwrap();
    yes(&id).unwrap();
    let t = settle(&id);
    assert_eq!((t.s("stage"), t.arr("coordinatorApprovals")[0].s("risk")), ("done", "risqué"), "{} {}", t.s("msg"), t.at("failure"));
}
/// Any other stop than the board's own check.
#[test]
fn any_other_failure() {
    let (w, id) = same_commit();
    for (stage, title) in [("review", "Review failed"), ("push", "Could not push the branch"), ("merge", "Merge conflict with main"), ("setup", "Setup still fails")] {
        set(&id, json!({ "failure": { "stage": stage, "title": title, "detail": "x" } })).unwrap();
        no(&w, &id, title);
    }
    set(&id, json!({ "stage": "working", "failure": null })).unwrap();
    let e = yes(&id).err().unwrap().msg;
    assert!(e.contains("not waiting for an approval"), "{e}");
}
/// The way out it names is one that works here: the risk review runs only after the board's check, so finishing again
/// would run the red check; and Jean's own yes is the one over that check, which a coordinator may ask Jean for.
#[test]
fn a_risky_task_with_no_risk_review_of_mains_merge_names_jeans_yes_over_the_check() {
    let (w, id) = reviewed("acme-gateway/\n", "acme-gateway/app.mjs");
    super::moved::checked_red_on_mains_merge(&w, &id);
    let e = yes(&id).err().unwrap().msg;
    assert!(e.contains("no risk review on the commit") && !e.contains("finish again"), "{e}");
    assert!(e.contains(&format!("herdr-projects approve {id} --anyway --why")) && !e.contains("(Approve)"), "{e}");
    let ask = format!("Peux-tu approuver {id} ? La revue du risque manque.");
    assert!(sw::coordinator::jeans_own::only_jean(&ask, &ask), "{ask}");
    approve_with(&id, None, true, WHY).unwrap();
}
