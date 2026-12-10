//! `add --from-pr` (docs/from-pr.md): a pull request opened outside the board goes through its check, review, class of
//! risk and QA on its own branch and merges at the head they saw; an agent starts on it only for work sent back.
use crate::common;
use common::*;
use serde_json::{json, Value};
use std::path::PathBuf;
use sw::actions::finish_line::approve;
use sw::cli::{flags::parse, tasks::command};
use sw::json::*;

mod main_kept;
mod pushed;
mod refused;
mod withdrawn;

pub const BRANCH: &str = "vm-interventions-15-11";
/// The check counts its runs, and refuses a branch that holds `broken`.
fn check_command(w: &World) -> String { format!("echo run >> {}; test ! -f broken", w.base.join("checks").display()) }

pub fn board(settings: Value) -> World {
    let mut s = json!({ "merge.by": "itself" });
    for (k, v) in settings.as_object().cloned().unwrap_or_default() { s[k] = v; }
    let w = world_with(Opts { repo: true, origin: true, settings: s, repo_settings: Some(json!({})), ..Default::default() });
    checked_with(&check_command(&w));
    declare(&w, "# des chemins seulement\nacme-gateway/\n");
    w
}
pub fn checked_with(cmd: &str) { sw::store::settings::change::set_value("check.command", &json!(cmd), &sw::store::settings::lookup::Scope::you()).unwrap(); }
pub fn declare(w: &World, text: &str) {
    std::fs::write(w.root.join(".risk-paths"), text).unwrap();
    git(&w.root, &["commit", "-qam", "declared"]); git(&w.root, &["push", "-q", "origin", "main"]);
}
/// The session that opened the pull request works in a clone of its own.
pub fn author(w: &World) -> PathBuf {
    let dir = w.base.join("author");
    if !dir.exists() { git(&w.base, &["clone", "-q", &w.base.join("origin.git").display().to_string(), "author"]); git(&dir, &["checkout", "-q", "-b", BRANCH]); }
    dir
}
/// A commit of one file on the pull request's branch, sent to origin's `to`.
pub fn pushes(w: &World, file: &str, text: &str, to: &str) -> String {
    let dir = author(w);
    let f = dir.join(file);
    std::fs::create_dir_all(f.parent().unwrap()).unwrap();
    std::fs::write(f, text).unwrap();
    git(&dir, &["add", "-A"]); git(&dir, &["commit", "-qm", file]); git(&dir, &["push", "-q", "origin", &format!("HEAD:refs/heads/{to}")]);
    git(&dir, &["rev-parse", "HEAD"]).trim().to_string()
}
pub fn view() -> Value {
    json!({ "number": 86, "url": "https://github.com/o/r/pull/86", "title": "VM : interventions reprises", "body": "Les interventions et leurs contrôles.", "state": "OPEN", "isCrossRepository": false,
        "headRefName": BRANCH, "baseRefName": "main", "statusCheckRollup": [], "comments": [], "reviews": [], "author": { "login": "me" } })
}
pub fn github(w: &World, view: Value, more: Value) {
    let mut c = json!({ "origin": w.base.join("origin.git").display().to_string(), "headBranch": BRANCH, "view": view });
    for (k, v) in more.as_object().cloned().unwrap_or_default() { c[k] = v; }
    w.gh_says(c);
}
/// workstation #86 (VM scripts, merged 2026-11-15 after « Oui pour les trois »): its shape, with no client's name nor contents.
pub fn opened(w: &World) -> String {
    pushes(w, "vm/check.sh", "1\n", BRANCH); pushes(w, "vm/interventions/tck-1988-02-installation.sh", "1\n", BRANCH);
    let head = pushes(w, "vm/interventions/tck-2045-01-mise-en-service.sh", "1\n", BRANCH);
    github(w, view(), json!({}));
    head
}
pub fn add(w: &World, n: &str, more: &[&str]) -> sw::err::Res<String> {
    let root = w.root_str();
    let mut a = vec!["add", "--from-pr", n, "--repo", root.as_str()];
    a.extend(more);
    let p = parse(&a.iter().map(|s| s.to_string()).collect::<Vec<_>>());
    sw::cli::flags::refuse_unknown("add", &p)?;
    command("add", &p).map(|r| r.0.t("id"))
}
pub fn taken(w: &World, more: &[&str]) -> String { add(w, "86", more).unwrap_or_else(|e| panic!("{}", e.msg)) }
pub fn until(id: &str, want: &str) -> Obj { let mut t = settle(id); for _ in 0..6 { if t.s("stage") != want { t = settle(id); } } assert_eq!(t.s("stage"), want, "{} {}", t.s("msg"), t.at("failure")); t }
/// The agents started: `r` a reviewer, `q` a QA, else the task's own.
pub fn started(w: &World) -> Vec<String> {
    calls(w).iter().filter(|c| c.starts_with("agent start")).map(|c| { let n = c.split(' ').nth(2).unwrap_or("").to_string(); n.rsplit('-').next().filter(|x| ["r", "q", "k"].contains(x)).unwrap_or("agent").to_string() }).collect()
}
pub fn merges(w: &World) -> Vec<String> { gh_log(w).lines().filter(|l| l.starts_with("pr merge")).map(String::from).collect() }
pub fn merged_at(w: &World, head: &str) { assert_eq!(merges(w), [format!("pr merge 86 --squash --match-head-commit {head}")], "{}", gh_log(w)); }
pub fn checks(w: &World) -> usize { read(&w.base.join("checks")).lines().count() }
/// A file of the repo at a commit origin holds (`git` takes its last line end off).
pub fn at(w: &World, head: &str, file: &str) -> String { git(&w.base.join("origin.git"), &["show", &format!("{head}:{file}")]) + "\n" }
pub fn fails() -> Value { json!({ "verdict": { "meets": true, "text": "No.", "findings": [{ "severity": "major", "subject": "Nom tronqué", "where": "vm/interventions/tck-1988-02-installation.sh", "proof": { "ran": "node vm/interventions/tck-1988-02-installation.sh", "saw": "un nom vide" } }] } }) }
pub fn fixes(file: &str) -> Value { json!({ "files": { file: "2\n" }, "commit": "fix", "note": "Fixed." }) }

#[test]
fn a_pull_request_opened_outside_the_board_is_checked_reviewed_classed_held_to_its_qa_and_merges_by_itself() {
    let w = board(json!({}));
    let head = opened(&w);
    let id = taken(&w, &[]);
    let t = until(&id, "done");
    assert_eq!(started(&w), ["r", "q"], "no agent of its own");
    assert_eq!(checks(&w), 1);
    assert_eq!((t.at("risk").s("class"), t.at("qa").s("plan"), t.at("qa").s("head")), ("ordinaire", "sans --plan : description de la PR", head.as_str()));
    assert_eq!((t.s("branch"), t.s("pr"), t.s("title")), (BRANCH, "https://github.com/o/r/pull/86", "VM : interventions reprises"));
    merged_at(&w, &head);
    assert!(!gh_log(&w).contains("pr create"), "{}", gh_log(&w));
    assert!(git(&w.root, &["branch", "--list", "work/*"]).is_empty(), "no branch of the board's");
}

#[test]
fn without_a_plan_it_waits_where_the_repo_declares_the_amounts() {
    let w = board(json!({}));
    declare(&w, "@montants\n@verify ~/v\n");
    opened(&w);
    let id = taken(&w, &[]);
    let t = until(&id, "approval");
    let keys: Vec<String> = t.at("risk").arr("criteria").iter().map(|c| c.t("key")).collect();
    assert!(t.at("risk").s("class") == "risqué" && keys.contains(&"montants".to_string()), "{}", t.at("risk"));
    assert!(merges(&w).is_empty());
    assert_eq!(started(&w), ["r", "q", "k"]);
}

#[test]
fn with_a_plan_the_qa_holds_it_against_that_plan() {
    let w = board(json!({}));
    opened(&w);
    let prd = w.base.join("prd.md");
    std::fs::write(&prd, "# Le plan\n").unwrap();
    let id = taken(&w, &["--plan", &prd.display().to_string()]);
    assert_eq!(until(&id, "done").at("qa").t("plan"), format!("plan : {}", prd.display()));
}

#[test]
fn a_proven_finding_starts_an_agent_on_the_pull_requests_branch_and_the_corrected_head_merges() {
    let w = board(json!({}));
    let first = opened(&w);
    w.script(json!({ "reviewer": [fails()], "worker": [fixes("vm/interventions/tck-1988-02-installation.sh")] }));
    let id = taken(&w, &[]);
    let t = until(&id, "done");
    assert_eq!(started(&w), ["r", "agent", "r", "q"]);
    assert_eq!(t.at("autoRounds").at("why"), &json!(["review"]));
    let head = t.t("reviewedHead");
    assert!(head != first, "the correction is on the branch");
    merged_at(&w, &head);
    assert!(!gh_log(&w).contains("pr create"));
    assert_eq!(at(&w, &head, "vm/interventions/tck-1988-02-installation.sh"), "2\n", "on the pull request's branch before it merged");
}

#[test]
fn the_agent_is_told_the_task_its_pull_request_and_the_finding_and_goes_on_from_its_branch() {
    let w = board(json!({}));
    opened(&w);
    w.script(json!({ "reviewer": [fails()], "worker": [{ "status": "working" }] }));
    let id = taken(&w, &[]);
    let t = until(&id, "working");
    let said = prompts(&w, t.at("link").s("pane"));
    assert_eq!(said.len(), 1, "{said:?}");
    for x in ["Work board task", "Nom tronqué", "https://github.com/o/r/pull/86", BRANCH] { assert!(said[0].contains(x), "{x}: {}", said[0]); }
    assert_eq!(t.at("expectedWake").s("reason"), "review", "the board's own turn");
}

#[test]
fn a_red_check_starts_one_too_and_a_gap_of_the_qa_does_not() {
    let w = board(json!({}));
    opened(&w);
    w.script(json!({ "qa": [{ "qa": { "elements": [{ "element": "Critère 1", "proof": "aucun test", "status": "manquant" }] } }] }));
    let id = taken(&w, &[]);
    assert!(!until(&id, "done").at("qa").b("conform"));
    assert_eq!(started(&w), ["r", "q"]);
    drop(w);
    let w = board(json!({}));
    opened(&w);
    pushes(&w, "broken", "1\n", BRANCH);
    w.script(json!({ "worker": [{ "git": [["rm", "-q", "broken"], ["commit", "-qm", "fix"]], "note": "Fixed." }] }));
    let id = taken(&w, &[]);
    until(&id, "done");
    assert_eq!(started(&w), ["agent", "r", "q"]);
}

#[test]
fn a_comment_written_before_it_was_taken_starts_no_agent() {
    let w = board(json!({}));
    declare(&w, "vm/\n");
    opened(&w);
    let mut v = view();
    v["comments"] = json!([{ "id": "c1", "author": { "login": "me" }, "body": "Vu." }]);
    github(&w, v, json!({}));
    let id = taken(&w, &[]);
    until(&id, "approval");
    sw::housekeeping::poll_prs();
    let t = until(&id, "approval");
    assert_eq!(started(&w), ["r", "q", "k"], "{}", t.s("msg"));
    approve(&id, None, false).unwrap();
    until(&id, "done");
}

#[test]
fn settings_that_start_an_agents_work_otherwise_do_not_apply_to_it() {
    let w = board(json!({ "attempts.by": 2, "plan.approve": "you" }));
    opened(&w);
    let id = taken(&w, &[]);
    until(&id, "done");
    assert_eq!(started(&w), ["r", "q"]);
}
