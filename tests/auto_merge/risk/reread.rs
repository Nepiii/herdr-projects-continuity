//! Right before the class at the merge, origin/main is read again at the remote: what another clone pushed counts, and a
//! read that fails makes the task risky and merges nothing.
use super::*;

/// A task that lands on develop, waiting for a yes as an ordinary one: nothing else fetches origin/main for it.
fn ordinary_on_develop(declared: &str, file: &str, more: &[&str]) -> (World, String) {
    let w = kept(json!({ "merge.by": "you", "workspace.from": "develop" }));
    declare(&w, Some(declared));
    git(&w.root, &["push", "-q", "origin", "main:develop"]);
    git(&w.root, &["fetch", "-q", "origin"]);
    let t = goes(&w, "", file, more);
    assert_eq!((t.s("stage"), t.at("risk").s("class")), ("approval", "ordinaire"), "{}", json!(t));
    w.gh_says(json!({ "origin": w.base.join("origin.git").display().to_string(), "view": { "baseRefName": "develop" } }));
    (w, t.t("id"))
}

#[test]
fn review_proposition_revoked_from_a_second_clone() {
    let (w, id) = ordinary_on_develop("@proposition changes/\n", "changes/a/prd.md", &["--proposition"]);
    let other = w.base.join("second");
    git(&w.base, &["clone", "-q", "-b", "main", &w.base.join("origin.git").display().to_string(), &other.display().to_string()]);
    std::fs::write(other.join(".risk-paths"), "a/\n").unwrap();
    git(&other, &["commit", "-qam", "revoked"]); git(&other, &["push", "-q", "origin", "main"]);
    approve(&id, None, false).unwrap();
    let t = settle(&id);
    assert_eq!((t.s("stage"), t.at("failure").s("stage")), ("failed", "check"), "{}", json!(t));
    assert!(!gh_log(&w).contains("pr merge"));
}
#[test]
fn a_read_of_origin_main_that_fails_merges_nothing_also_at_a_second_yes() {
    for (file, more) in [("f.txt", &[][..]), ("changes/a/prd.md", &["--proposition"][..])] {
        let (w, id) = ordinary_on_develop("@proposition changes/\n", file, more);
        // origin's main is not there to read; the copy of it here still is.
        git(&w.base.join("origin.git"), &["update-ref", "-d", "refs/heads/main"]);
        for _ in 0..2 {
            approve(&id, None, false).unwrap();
            waits(&w, &settle(&id), "declaration");
        }
    }
}
