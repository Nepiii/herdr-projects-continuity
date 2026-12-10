//! The jobs a pull request must have passed are those of the workflow on the branch it merges into, not its own copy:
//! each of them (here two, `check` and `macos`) green on the very commit that would merge, read both ways
//! (GitHub's own list, and Actions only). Red, cancelled: nothing merges. Pending, queued, skipped, neutral, absent, no
//! run at all, a workflow the pull request changed or deleted: it waits, and past `check.timeout` waits for you.
use crate::common;
use crate::pull_requests_checks::{merged, none, pr_world};
use common::*;
use serde_json::{json, Value};
use sw::actions::finish_line;
use sw::housekeeping::poll_prs;
use sw::json::*;

const CI: &str = ".github/workflows/ci.yml";
const FLOW: &str = "name: Check\non:\n  push:\n    branches: [main]\n  pull_request:\njobs:\n  check:\n    runs-on: x\n  macos:\n    runs-on: y\n";
const JOBS: [&str; 2] = ["check", "macos"];
const URL: &str = "https://github.com/o/r/actions/runs/5";
type Ran = (&'static str, &'static str);
const GREEN: Ran = ("completed", "success");
fn other(job: &str) -> &'static str { if job == "check" { "macos" } else { "check" } }

/// A repo whose main holds `flow` (at origin too), and a task whose pull request changes a file, and `changed` as well.
fn on_main(flow: &str, changed: Option<&str>) -> (World, String, String) {
    let w = pr_world(json!({ "review.rounds": 0 }));
    std::fs::create_dir_all(w.root.join(".github/workflows")).unwrap();
    std::fs::write(w.root.join(CI), flow).unwrap();
    git(&w.root, &["add", "-A"]); git(&w.root, &["commit", "-qm", "ci"]); git(&w.root, &["push", "-q", "origin", "main"]);
    let mut files = json!({ "f.txt": "v1\n" });
    if let Some(c) = changed { files[CI] = json!(c); }
    w.script(json!({ "worker": [{ "files": files, "commit": "v1", "note": "Did v1." }] }));
    let id = to_approval(&w, "Guarded");
    let head = task(&id).t("prHead");
    (w, id, head)
}
/// What GitHub says of `head`: its run of ci.yml (`None`: none) and that run's jobs. `blind`: a token without Checks.
fn says(head: &str, run: Option<Ran>, jobs: &[(&str, Ran)], blind: bool) -> Value {
    let mut view = none(head);
    view["statusCheckRollup"] = jobs.iter().enumerate().map(|(i, (n, (s, c)))| json!({ "__typename": "CheckRun", "name": n, "status": s.to_uppercase(), "conclusion": c.to_uppercase(), "workflowName": "Check", "detailsUrl": format!("{URL}/job/{}", 50 + i) })).collect();
    json!({ "view": view, "noChecks": blind, "runsHead": head, "runs": run.map(|(s, c)| vec![json!([CI, s, c, URL, "Check"])]).unwrap_or_default(),
        "jobs": { "5": jobs.iter().enumerate().map(|(i, (n, (s, c)))| json!([n, s, c, format!("{URL}/job/{}", 50 + i)])).collect::<Vec<_>>() }, "statuses": [] })
}
fn approve(id: &str) -> Obj { finish_line::approve(id, None, false).unwrap(); settle(id) }
/// Approved, looked at again and again, and past `check.timeout`: never merged, and it is yours then.
fn never_merges(w: &World, id: &str, what: &str) {
    approve(id);
    for _ in 0..2 { poll_prs(); settle(id); }
    assert!(!merged(w), "{what}: merged\n{}", gh_log(w));
    sw::clock::set(Some(sw::clock::now() + 4 * 3_600_000));
    for _ in 0..2 { poll_prs(); settle(id); }
    assert!(!merged(w), "{what}: merged past check.timeout");
    assert_eq!(task(id).s("stage"), "approval", "{what}: {}", task(id).s("msg"));
}
/// For each of the two jobs, read both ways: `job` as `bad` (None: not in the run), the other green, the run as `run`.
fn each(run: Ran, bad: Option<Ran>) {
    for blind in [false, true] { for job in JOBS {
        let (w, id, head) = on_main(FLOW, None);
        let mut jobs = vec![(other(job), GREEN)];
        if let Some(b) = bad { jobs.push((job, b)); }
        w.gh_says(says(&head, Some(run), &jobs, blind));
        never_merges(&w, &id, &format!("{job} {bad:?}, blind {blind}"));
        drop(w); // one world at a time
    } }
}

#[test]
fn both_green_on_the_commit_that_would_merge_it_merges() {
    for blind in [false, true] {
        let (w, id, head) = on_main(FLOW, None);
        w.gh_says(says(&head, Some(GREEN), &[("check", GREEN), ("macos", GREEN)], blind));
        let t = approve(&id);
        assert_eq!(t.s("stage"), "done", "{}", t.at("failure")); assert!(merged(&w));
        drop(w);
    }
}
#[test]
fn a_red_job_never_merges() { each(("completed", "failure"), Some(("completed", "failure"))); }
#[test]
fn a_cancelled_job_never_merges() { each(("completed", "cancelled"), Some(("completed", "cancelled"))); }
#[test]
fn a_job_that_still_runs_never_merges() { each(("in_progress", ""), Some(("in_progress", ""))); }
#[test]
fn a_job_queued_with_no_machine_never_merges() { each(("queued", ""), Some(("queued", ""))); }
#[test]
fn a_skipped_job_never_merges() { each(GREEN, Some(("completed", "skipped"))); }
#[test]
fn a_neutral_job_never_merges() { each(GREEN, Some(("completed", "neutral"))); }
#[test]
fn a_job_absent_from_the_list_never_merges() { each(GREEN, None); }
#[test]
fn no_run_of_the_workflow_never_merges_even_with_both_jobs_listed_green_by_another() {
    for blind in [false, true] {
        let (w, id, head) = on_main(FLOW, None);
        w.gh_says(says(&head, None, &[], blind));
        never_merges(&w, &id, &format!("no run, blind {blind}"));
        drop(w);
    }
    let (w, id, head) = on_main(FLOW, None);
    let mut s = says(&head, Some(GREEN), &[("check", GREEN), ("macos", GREEN)], false);
    s["runs"] = json!([[".github/workflows/other.yml", "completed", "success", URL, "Check"]]);
    w.gh_says(s);
    never_merges(&w, &id, "both jobs green, of another workflow's run");
}
#[test]
fn a_workflow_the_pull_request_changed_to_drop_skip_or_rename_a_job_or_to_start_on_nothing_never_merges() {
    let cut = |job: &str| FLOW.replace(&format!("  {job}:\n    runs-on: {}\n", if job == "check" { "x" } else { "y" }), "");
    for blind in [false, true] { for job in JOBS {
        let skip = FLOW.replace(&format!("  {job}:\n"), &format!("  {job}:\n    if: false\n"));
        let name = FLOW.replace(&format!("  {job}:\n"), &format!("  {job}2:\n"));
        let renamed = format!("{job}2");
        let cases: [(&str, String, Vec<(&str, Ran)>); 3] = [
            ("dropped", cut(job), vec![(other(job), GREEN)]),
            ("skipped", skip, vec![(other(job), GREEN), (job, ("completed", "skipped"))]),
            ("renamed", name, vec![(other(job), GREEN), (renamed.as_str(), GREEN)]),
        ];
        for (what, flow, jobs) in cases {
            let (w, id, head) = on_main(FLOW, Some(&flow));
            w.gh_says(says(&head, Some(GREEN), &jobs, blind));
            never_merges(&w, &id, &format!("{job} {what}, blind {blind}"));
            drop(w);
        }
    } }
    // its triggers taken away: GitHub starts no run, and lists nothing
    let (w, id, head) = on_main(FLOW, Some("name: Check\non: workflow_dispatch\njobs:\n  check:\n    runs-on: x\n  macos:\n    runs-on: y\n"));
    w.gh_says(says(&head, None, &[], false));
    never_merges(&w, &id, "no triggers");
}
#[test]
fn a_workflow_the_pull_request_deleted_never_merges() {
    for blind in [false, true] {
        let (w, id, _) = on_main(FLOW, None);
        // the task's own branch deletes it: committed and pushed as the reviewed head
        let tree = std::path::PathBuf::from(task(&id).s("worktree"));
        git(&tree, &["rm", "-q", CI]); git(&tree, &["commit", "-qm", "no ci"]); git(&tree, &["push", "-q", "origin", "HEAD"]);
        let head = git(&tree, &["rev-parse", "HEAD"]);
        sw::store::tasks::set(&id, json!({ "prHead": head })).unwrap();
        w.gh_says(says(&head, None, &[], blind));
        never_merges(&w, &id, &format!("deleted, blind {blind}"));
        drop(w);
    }
}
#[test]
fn both_green_on_an_earlier_commit_only_never_merge_the_one_made_by_taking_main_in() {
    for blind in [false, true] {
        let (w, id, head) = on_main(FLOW, None);
        // main moves on at origin once the task was approved at its own commit
        std::fs::write(w.root.join("b.txt"), "two\n").unwrap();
        git(&w.root, &["add", "-A"]); git(&w.root, &["commit", "-qm", "main moved"]); git(&w.root, &["push", "-q", "origin", "main"]);
        let mut s = says(&head, Some(GREEN), &[("check", GREEN), ("macos", GREEN)], blind);
        s["origin"] = json!(w.base.join("origin.git").display().to_string()); s["newer"] = json!([]);
        w.gh_says(s);
        approve(&id);
        for _ in 0..3 { poll_prs(); settle(&id); }
        let now = task(&id).t("prHead");
        assert_ne!(now, head, "main was taken in"); assert!(!merged(&w), "{}", gh_log(&w));
        // green on the new one: merged
        let mut s = says(&now, Some(GREEN), &[("check", GREEN), ("macos", GREEN)], blind);
        s["origin"] = json!(w.base.join("origin.git").display().to_string());
        w.gh_says(s);
        poll_prs(); let t = settle(&id);
        assert_eq!(t.s("stage"), "done", "{} {}", t.t("msg"), t.at("failure")); assert!(merged(&w));
        drop(w);
    }
}
#[test]
fn checks_github_still_gives_of_the_commit_before_never_merge_the_reviewed_one() {
    // GitHub names the reviewed commit, then, asked for its checks, answers with the commit before, green
    let (w, id, head) = on_main(FLOW, None);
    let old = git(&w.root, &["rev-parse", "HEAD"]);
    let mut s = says(&old, Some(GREEN), &[("check", GREEN), ("macos", GREEN)], false);
    s["view"]["headRefOid"] = json!(head); s["rollupHead"] = json!(old);
    w.gh_says(s);
    approve(&id);
    for _ in 0..2 { poll_prs(); settle(&id); }
    assert!(!merged(&w), "{}", gh_log(&w));
}
#[test]
fn no_run_never_merges_where_github_actions_was_turned_off_either() {
    for blind in [false, true] {
        let (w, id, head) = on_main(FLOW, None);
        let mut s = says(&head, None, &[], blind);
        s["actionsOff"] = json!(true);
        w.gh_says(s);
        never_merges(&w, &id, &format!("actions off, blind {blind}"));
        drop(w);
    }
}
