//! A task's `workspace.branch` changed on the way: the worktree already on the new branch is adopted and the work
//! merges; a worktree still on the old one has it renamed, with its commits; unchanged, a worktree on another branch is
//! refused as "Task is on the wrong branch", whose next step names the board's command that settles it.
use crate::common;
use common::*;
use serde_json::json;
use std::path::Path;
use sw::actions::settings::{settings_command, Where};
use sw::actions::{finish_line, talk};
use sw::json::*;

fn tree(t: &Obj) -> &Path { Path::new(t.s("worktree")) }
/// A task whose agent stopped to ask: its worktree can be put on another branch before the work is done.
fn asking(w: &World, title: &str) -> String {
    w.script(json!({ "worker": [{ "note": "Which one?" }, { "files": { "f.txt": "v1\n" }, "commit": "v1", "note": "Did v1." }] }));
    let id = w.add(title); delegate(&id); assert_eq!(settle(&id).s("stage"), "asks"); id
}
fn set_branch(id: &str, pattern: &str) -> String {
    let w = Where { task: Some(id.into()), repo: None, automation: None, coord: None };
    settings_command("set", &["set".into(), "workspace.branch".into(), pattern.into()], &w, Some(json!(pattern))).unwrap().1
}

#[test]
fn a_worktree_already_on_the_new_branch_is_adopted_and_the_work_merges() {
    let w = world();
    let id = asking(&w, "Adopted");
    let t = task(&id);
    let new = format!("prop-{}", t.t("n"));
    git(tree(&t), &["checkout", "-q", "-b", &new]);
    talk::tell(&id, "The first one.", false).unwrap();
    let t = settle(&id);
    assert_eq!(t.at("failure").s("title"), "Task is on the wrong branch");
    assert!(t.at("failure").s("next").contains("herdr-projects set workspace.branch 'prop-{n}' --task"), "{}", t.at("failure").s("next"));
    let said = set_branch(&id, "prop-{n}");
    assert!(said.contains(&format!("now goes on with {new}")), "{said}");
    let t = task(&id);
    assert_eq!(t.s("branch"), new); assert_eq!(t.at("branchFollowed").s("how"), "adopted");
    assert_eq!(finish_line::details(&id).unwrap().at("branchFollowed").s("to"), new);
    let before = prompts(&w, task(&id).at("link").s("pane")).len();
    assert!(finish_line::send_error(&id).unwrap().msg.contains("trying again"), "the board's own step, not the agent's");
    let t = settle(&id);
    assert_eq!(prompts(&w, t.at("link").s("pane")).len(), before, "nothing sent to the agent");
    assert_eq!(t.s("stage"), "approval", "{}", t.at("failure"));
    finish_line::approve(&id, None, false).unwrap();
    let t = settle(&id);
    assert_eq!(t.s("stage"), "done", "{}", t.at("failure"));
    assert_eq!(read(&w.root.join("f.txt")), "v1\n");
}

#[test]
fn a_worktree_on_the_old_branch_has_it_renamed_with_its_commits_and_an_old_push_is_said_not_deleted() {
    let w = world();
    let id = asking(&w, "Renamed");
    let t = task(&id);
    let old = t.t("branch");
    let start = git(tree(&t), &["rev-parse", "HEAD"]);
    git(tree(&t), &["update-ref", &format!("refs/remotes/origin/{old}"), &start]); // pushed under its old name
    // changed while the agent works: the branch follows when it finishes
    sw::store::settings::change::set_value("workspace.branch", &json!("prop-{n}"), &sw::store::settings::lookup::Scope::task(&t)).unwrap();
    talk::tell(&id, "The first one.", false).unwrap();
    let t = settle(&id);
    let new = format!("prop-{}", t.t("n"));
    assert_eq!(t.s("stage"), "approval", "{}", t.at("failure"));
    assert_eq!(t.s("branch"), new); assert_eq!(sw::store::repos::branch_of(tree(&t)), new);
    assert_eq!(git(tree(&t), &["log", "--format=%s", "-1"]), "v1", "the commit is kept");
    assert!(git(tree(&t), &["branch", "--list", &old]).is_empty(), "renamed, not copied");
    let f = t.at("branchFollowed");
    assert_eq!(f.s("how"), "renamed"); assert_eq!(f.at("pushed"), &json!(true));
    assert!(f.s("note").contains("left there, not deleted"), "{}", f.s("note"));
    finish_line::approve(&id, None, false).unwrap();
    assert_eq!(settle(&id).s("stage"), "done");
}

#[test]
fn with_the_setting_unchanged_a_worktree_on_another_branch_is_refused_as_before() {
    let w = world();
    let id = asking(&w, "Strayed");
    let t = task(&id);
    let old = t.t("branch");
    git(tree(&t), &["checkout", "-q", "-b", &format!("stray-{}", t.t("n"))]);
    talk::tell(&id, "The first one.", false).unwrap();
    let t = settle(&id);
    assert_eq!(t.s("stage"), "failed"); assert_eq!(t.at("failure").s("title"), "Task is on the wrong branch");
    assert_eq!(t.s("branch"), old); assert!(!t.b("branchFollowed"));
    assert!(sw::branch_follow::plan(&t).is_none());
    let next = t.at("failure").t("next");
    assert!(next.contains("herdr-projects set workspace.branch 'stray-{n}' --task"), "{next}");
    // pasteable: the task's short reference alone, no folder in brackets
    let short = sw::store::keys::say_id(&id, &sw::store::keys::repo_keys());
    assert!(next.contains(&format!("--task {short}, then herdr-projects retry {short}.")), "{next}");
}

#[test]
fn a_branch_changed_from_the_boards_settings_page_is_followed_too() {
    let w = world();
    let id = asking(&w, "From the panel");
    let t = task(&id);
    let new = format!("prop-{}", t.t("n"));
    git(tree(&t), &["checkout", "-q", "-b", &new]);
    talk::tell(&id, "The first one.", false).unwrap();
    assert_eq!(settle(&id).at("failure").s("title"), "Task is on the wrong branch");
    sw::board::job_far::set(&id, "workspace.branch", Some("prop-{n}".into()), &sw::board::state::Whose::Task).unwrap();
    finish_line::send_error(&id).unwrap();
    let t = settle(&id);
    assert_eq!(t.s("stage"), "approval", "{}", t.at("failure"));
    assert_eq!(t.s("branch"), new); assert_eq!(t.at("branchFollowed").s("how"), "adopted");
}

#[test]
fn a_worktree_on_a_branch_without_the_tasks_number_is_given_no_command_that_would_settle_nothing() {
    let w = world();
    let id = asking(&w, "No number");
    git(tree(&task(&id)), &["checkout", "-q", "-b", "feature-proposition"]);
    talk::tell(&id, "The first one.", false).unwrap();
    let t = settle(&id);
    assert_eq!(t.at("failure").s("title"), "Task is on the wrong branch");
    assert!(!t.at("failure").s("next").contains("set workspace.branch"), "{}", t.at("failure").s("next"));
    assert!(t.at("failure").s("next").contains("git switch"));
}
