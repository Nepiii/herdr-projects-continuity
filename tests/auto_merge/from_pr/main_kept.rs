//! Origin's main branch is never written by a pull request taken over: refused at `add`, and again right before its
//! branch is sent.
use super::*;

fn bare(w: &World) -> PathBuf { w.base.join("origin.git") }
fn head(w: &World, branch: &str) -> String { git(&bare(w), &["rev-parse", &format!("refs/heads/{branch}")]).trim().to_string() }
/// A branch of origin with a commit main does not have.
fn release(w: &World) { pushes(w, "acme-gateway/release-only.sh", "1\n", "release"); }
fn asked(w: &World, from: &str, into: &str) -> String {
    let mut v = view();
    v["headRefName"] = json!(from); v["baseRefName"] = json!(into);
    github(w, v, json!({ "headBranch": from }));
    let e = add(w, "86", &[]).err().map(|e| e.msg).unwrap_or_default();
    assert!(sw::flow::live::board(true).is_empty() == !e.is_empty());
    e
}

#[test]
fn review62_taking_main_as_pr_head_does_not_publish_to_main_before_approval() {
    let w = board(json!({}));
    release(&w);
    git(&w.root, &["checkout", "-q", "--detach"]); // main is checked out nowhere: not refused for that
    let was = head(&w, "main");
    let e = asked(&w, "main", "release");
    for t in sw::flow::live::board(true) { settle(t.s("id")); }
    assert_eq!(head(&w, "main"), was);
    assert!(e.contains("Nothing was added") && e.contains("main"), "{e}");
}

#[test]
fn a_source_that_is_the_default_or_the_base_a_base_that_is_not_main_and_a_default_nobody_knows_are_refused() {
    let w = board(json!({}));
    opened(&w);
    release(&w);
    git(&w.root, &["checkout", "-q", "--detach"]);
    for (from, into) in [("main", "main"), (BRANCH, "release"), ("release", "release"), (BRANCH, BRANCH)] { let e = asked(&w, from, into); assert!(e.contains("Nothing was added"), "{from} {into}: {e}"); }
    // another default branch than main: it is no source either
    git(&bare(&w), &["symbolic-ref", "HEAD", &format!("refs/heads/{BRANCH}")]);
    assert!(asked(&w, BRANCH, "main").contains("default branch"));
    git(&bare(&w), &["symbolic-ref", "HEAD", "refs/heads/none"]);
    assert!(asked(&w, BRANCH, "main").contains("default branch"));
}

#[test]
fn right_before_it_is_sent_the_branch_is_looked_at_again() {
    for to in [format!("refs/heads/{BRANCH}"), "refs/heads/none".to_string()] {
        let w = board(json!({}));
        let first = opened(&w);
        std::fs::write(w.root.join("other.txt"), "main\n").unwrap(); // main moved: there is something to send
        git(&w.root, &["add", "-A"]); git(&w.root, &["commit", "-qm", "main moved"]); git(&w.root, &["push", "-q", "origin", "main"]);
        checked_with(&format!("git --git-dir {} symbolic-ref HEAD {to}", bare(&w).display()));
        let id = taken(&w, &[]);
        let t = until(&id, "failed");
        assert!(t.at("failure").s("detail").contains("default branch"), "{to}: {}", t.at("failure"));
        assert_eq!(head(&w, BRANCH), first, "{to}: nothing was sent");
        assert!(merges(&w).is_empty());
    }
}

/// A push configured in the repo (`remote.origin.push`) says nothing of where the board sends the branch.
#[test]
fn review62_configured_origin_push_refspec_must_not_publish_to_main() {
    for to in ["main", "elsewhere"] {
        let w = board(json!({}));
        declare(&w, "vm/\n");
        opened(&w);
        git(&w.root, &["config", "--add", "remote.origin.push", &format!("refs/heads/{BRANCH}:refs/heads/{to}")]);
        w.script(json!({ "reviewer": [fails()], "worker": [fixes("vm/interventions/tck-1988-02-installation.sh")] }));
        let was = head(&w, "main");
        let id = taken(&w, &[]);
        let t = until(&id, "approval");
        assert_eq!(head(&w, "main"), was, "{to}: main was written before any yes");
        assert_eq!(head(&w, BRANCH), t.s("reviewedHead"), "{to}: the correction is on the pull request's branch");
        assert!(git(&bare(&w), &["for-each-ref", "refs/heads/elsewhere"]).is_empty(), "{to}");
    }
}
