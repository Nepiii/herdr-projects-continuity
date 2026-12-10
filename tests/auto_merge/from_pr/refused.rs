//! What `add --from-pr` refuses: nothing is added, and no repo becomes the board's by it.
use super::*;

fn refused(w: &World, n: &str, more: &[&str], says: &str) {
    let e = add(w, n, more).err().unwrap_or_else(|| panic!("{n} {more:?} was taken")).msg;
    assert!(e.contains(says) && e.contains("Nothing was added"), "{n} {more:?}: {e}");
    assert!(sw::flow::live::board(true).is_empty() && started(w).is_empty());
}

#[test]
fn a_pull_request_that_is_closed_merged_of_a_fork_or_unknown() {
    let w = board(json!({}));
    opened(&w);
    for (key, v, says) in [
        ("state", json!("CLOSED"), "closed"), ("state", json!("MERGED"), "merged"), ("isCrossRepository", json!(true), "fork"),
        // absent, or of another type: refused the same way
        ("state", Value::Null, "state"), ("state", json!("open?"), "state"), ("isCrossRepository", Value::Null, "fork"), ("isCrossRepository", json!("false"), "fork"),
        ("headRefName", Value::Null, "branch"), ("baseRefName", json!(""), "branch"), ("url", json!(""), "pull request 86"), ("url", json!("https://github.com/o/r/pull/8"), "pull request 86"),
    ] {
        let mut x = view();
        x[key] = v;
        github(&w, x, json!({}));
        refused(&w, "86", &[], says);
    }
    github(&w, view(), json!({ "viewFail": "GraphQL: Could not resolve to a PullRequest with the number of 404." }));
    refused(&w, "404", &[], "Could not resolve");
    // what GitHub names is not what origin holds: another repository's pull request
    github(&w, view(), json!({ "headBranch": "main" }));
    refused(&w, "86", &[], "origin");
    let asked = gh_log(&w).len();
    for n in ["", "0", "-1", "abc", BRANCH, "https://github.com/o/r/pull/86", "8 8"] { refused(&w, n, &[], "number"); }
    assert_eq!(gh_log(&w).len(), asked, "GitHub is not asked for what is no number");
}

#[test]
fn a_repo_the_board_does_not_drive_or_that_has_no_origin() {
    let w = board(json!({}));
    opened(&w);
    let repos = sw::store::repos::known_repos();
    git(&w.root, &["rm", "-q", ".herdr-projects.json"]); git(&w.root, &["commit", "-qm", "no board"]);
    refused(&w, "86", &[], ".herdr-projects.json");
    let plain = w.base.join("plain");
    std::fs::create_dir_all(&plain).unwrap();
    std::fs::write(plain.join(".herdr-projects.json"), "{}").unwrap();
    let p = parse(&["add", "--from-pr", "86", "--repo", &plain.display().to_string()].map(String::from));
    assert!(command("add", &p).unwrap_err().msg.contains("Nothing was added"));
    assert_eq!(sw::store::repos::known_repos(), repos);
}

#[test]
fn a_branch_that_is_checked_out_or_has_commits_here_that_were_not_pushed() {
    let w = board(json!({}));
    let head = opened(&w);
    git(&w.root, &["fetch", "-q", "origin"]);
    git(&w.root, &["checkout", "-q", BRANCH]);
    refused(&w, "86", &[], &format!("git -C '{}' switch --detach", w.root.canonicalize().unwrap().display()));
    // what the refusal says frees it, and its files stay
    git(&w.root, &["switch", "-q", "--detach"]);
    assert!(w.root.join("vm/check.sh").exists());
    sw::from_pr::read(&w.root, "86").unwrap_or_else(|e| panic!("{}", e.msg));
    git(&w.root, &["checkout", "-q", BRANCH]);
    std::fs::write(w.root.join("mine.txt"), "mine\n").unwrap();
    git(&w.root, &["add", "-A"]); git(&w.root, &["commit", "-qm", "mine"]);
    git(&w.root, &["checkout", "-q", "main"]);
    refused(&w, "86", &[], "not pushed");
    // only behind: it comes up to what was pushed
    git(&w.root, &["branch", "-q", "-f", BRANCH, &format!("origin/{BRANCH}~1")]);
    let id = taken(&w, &[]);
    until(&id, "done");
    merged_at(&w, &head);
}

#[test]
fn a_plan_that_is_not_there_and_what_does_not_go_with_it() {
    let w = board(json!({}));
    opened(&w);
    refused(&w, "86", &["--plan", "/no/such/prd.md"], "/no/such/prd.md");
    refused(&w, "86", &["--plan"], "--plan");
    for more in [&["--on", "vm"][..], &["--after", "x/1"], &["--research"], &["--chat"], &["--proposition"], &["--desc", "x"], &["--delegate"], &["--merge.by", "you"], &["A title"]] { refused(&w, "86", more, "--from-pr takes only"); }
}

#[test]
fn the_help_says_it() { assert!(sw::cli::help::HELP.contains("herdr-projects add --from-pr N [--repo NAME|PATH] [--plan PATH]")); }
