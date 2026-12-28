//! A yes over the board's own failed check (docs/approve-over-check.md): what `approve <id> --anyway --why` needs when that check
//! alone stopped a task (`ready`), and what such a yes covers until the merge: the commit it was given for, or that one with
//! main merged in by the board (`stands`). It never replaces GitHub's checks, the review or the rules of a risky task. Kept
//! on the task as `overCheck`: the commit, the reason, the tests that failed, who said yes and when.
use super::risk_review;
use crate::err::Res;
use crate::flow::git::{dirty, head_of};
use crate::json::*;
use crate::land::{checks, readable};
use crate::runner::Guard;
use crate::store::check_output::failing;
use crate::store::repos::{branch_of, folder_of, git_out};
use crate::store::reviews::passed_review;
use crate::store::tasks::{one_line, Task};
use crate::sync;
use std::path::Path;

/// The record on the task, and the mark on its `mergeIntent` while that yes is carried out.
pub const KEY: &str = "overCheck";
/// Stopped by a failure of the board's check.
pub fn stopped(t: &Obj) -> bool { t.s("stage") == "failed" && t.at("failure").s("stage") == "check" }
/// At its yes again after such a yes (its merge failed): its check never passed, so it takes the same yes again.
pub fn owed(t: &Obj) -> bool { t.s("stage") == "approval" && t.at(KEY).is_object() }
/// Is a merge on such a yes under way?
pub fn under_way(t: &Obj) -> bool { t.at("mergeIntent").b(KEY) }
/// The command that gives it.
pub fn command(id: &str) -> String { format!("herdr-projects approve {id} --anyway --why \"<your reason>\"") }
fn short(c: &str) -> String { c.chars().take(7).collect() }

/// HEAD of `tree` is `from`, or `from` with nothing but clean merges of main (`main`, or a commit it holds) on top.
fn only_main_since(tree: &str, from: &str, main: &str) -> bool {
    if from.is_empty() { return false; }
    if head_of(Path::new(tree)) == from { return true; }
    let m = sync::merge_only(tree, from, main);
    m.b("ok") && m.arr("resolved").is_empty()
}
/// What the yes is given for: the task's commit, the pull request's, and the tests that failed.
pub struct Ready { pub head: String, pub pr_head: String, pub tests: Vec<String> }
/// Everything such a yes needs, asked now, GitHub last. Err: the first thing missing, in words.
pub fn ready(t: &Task, why: &str) -> Result<Ready, String> {
    let id = t.s("id");
    if why.trim().is_empty() { return Err(format!("say why you merge it all the same: {}", command(id))); }
    if !t.b("pr") { return Err("it has no pull request, so GitHub's checks judged nothing of it".into()); }
    let (root, tree) = (folder_of(id), sync::tree_of(t));
    let tp = Path::new(&tree);
    if tree.is_empty() { return Err("its worktree is gone".into()); }
    if branch_of(tp) != t.s("branch") { return Err(format!("its worktree is not on its own branch {}", t.s("branch"))); }
    if !dirty(tp).is_empty() { return Err(format!("its worktree has changes that are not committed ({tree})")); }
    let head = head_of(tp);
    if head.is_empty() { return Err(format!("the commit of its worktree could not be read ({tree})")); }
    if let Some(out) = crate::risk_class::proposition_red(t, &head, &Ok(())) { return Err(out); }
    let main = sync::known_target(t, &mut Default::default());
    match passed_review(t) {
        None => return Err("no review of it passed, and --anyway over a failed check does not replace the review".into()),
        Some((_, of, _)) if !only_main_since(&tree, &of, &main) => return Err(format!("its review passed on another commit ({}), and more than a clean merge of main came since ({})", short(&of), short(&head))),
        _ => {}
    }
    if let Some(no) = risks(t, &head) { return Err(no); }
    let pr = t.s("pr");
    let first = |s: &str| one_line(s.lines().find(|l| !l.trim().is_empty()).unwrap_or("no answer"), 200);
    let read = readable::pr_view(&root, pr, "state,headRefOid,baseRefName,mergeable,reviewDecision").map_err(|said| format!("its pull request could not be read on GitHub ({})", first(&said)))?;
    let v = &read.view;
    if v.s("state") != "OPEN" { return Err(format!("its pull request {pr} is not open ({})", v.s("state").to_lowercase())); }
    let at = v.t("headRefOid");
    // The board's own clean merge of main waits here unpushed when its check failed on it: it is pushed then, and GitHub's
    // checks judge it before it merges (land/checks.rs).
    if !only_main_since(&tree, &at, &main) { return Err(format!("its pull request is at {}, not at the task's commit {}, and more than a clean merge of main lies between", short(&at), short(&head))); }
    let base = if v.b("baseRefName") { v.t("baseRefName") } else { sync::main_branch(&root, t) };
    match v.s("mergeable") {
        "MERGEABLE" => {}
        "CONFLICTING" => return Err(format!("its pull request conflicts with {base}")),
        _ => return Err(format!("GitHub does not say yet whether its pull request conflicts with {base}: ask again in a moment")),
    }
    if v.s("reviewDecision") == "CHANGES_REQUESTED" { return Err("a reviewer asked for changes on its pull request".into()); }
    checks::green_on(t, &at, &read, &root, &base)?;
    // Kept with the failure when the check failed; read from its detail for one that failed before the board kept them.
    let f = t.at("failure");
    let tests = if stopped(t) { if f.at("tests").is_array() { strings(f.at("tests")) } else { failing(f.s("detail")) } } else { strings(t.at(KEY).at("tests")) };
    Ok(Ready { head, pr_head: at, tests })
}
/// The rules of a risky task at `head`, for a yes in Jean's place: its risk review passed at `high` on that very commit. Jean's
/// own yes needs none, as for any other merge (risk_review.rs).
fn risks(t: &Task, head: &str) -> Option<String> {
    if crate::risk_class::ordinary(t) || crate::who_speaks::you() { return None; }
    if let Some(no) = jeans_at(t, head) { return Some(no); }
    let v = t.at(risk_review::KEY);
    (!v.b("meets")).then(|| format!("its risk review (effort {}) found the risks not handled: {}. --anyway over a failed check does not replace it", v.s("effort"), one_line(v.s("text"), 300)))
}
fn jeans_at(t: &Obj, head: &str) -> Option<String> { let mut at = t.clone(); at.put("reviewedHead", head); risk_review::jeans(&at) }
/// Stopped by the board's check, and risky with no risk review that lets a coordinator pass over it: Jean's yes only.
pub fn for_jean(t: &Task) -> bool { stopped(t) && !crate::risk_class::ordinary(t) && jeans_at(t, &head_of(Path::new(&sync::tree_of(t)))).is_some() }
/// Why an approve of this task is refused before anything is looked at: no `--anyway` on one whose check failed, or
/// `--anyway` on one that something else stopped.
pub fn not_this_way(t: &Obj, anyway: bool) -> Option<String> {
    let id = t.s("id");
    if !anyway && (stopped(t) || owed(t)) {
        return Some(format!("{id} is not waiting for an approval to merge: the board's check failed on it. When that check alone is wrong and GitHub's checks are green on its commit: {}", command(id)));
    }
    if !anyway || t.s("stage") != "failed" || stopped(t) { return None; }
    let f = t.at("failure");
    Some(format!("{id} is not waiting for an approval to merge: it stopped on \"{}\". On a task that failed, --anyway passes over a failure of the board's own check only", if f.b("title") { f.s("title") } else { t.s("msg") }))
}
/// Asked by the finish line once the branch is up to date: does the yes under way still cover what is there? Yes: the
/// check is not run (it is what the yes passes over) and GitHub's judge the commit. No: with other work on the branch,
/// or a conflict that was resolved, that yes is over and the task goes through the whole line, to a new yes.
pub fn stands(g: &mut Guard, tree: &str, main: &str) -> Res<bool> {
    let t = g.check()?;
    if !t.at(KEY).is_object() { return Ok(false); }
    let on = under_way(&t);
    let ok = on && !tree.is_empty() && only_main_since(tree, t.at(KEY).s("head"), main);
    let head = if ok { head_of(Path::new(tree)) } else { String::new() };
    g.set(|t| if ok { t.obj_mut(KEY).put("head", head.clone()); } else { t.put(KEY, Value::Null); if on { t.put("mergeIntent", Value::Null); } })?;
    Ok(ok)
}
/// What the merge says of it, after its own words: empty for any other merge.
pub fn said(t: &Obj) -> String {
    if !under_way(t) { return String::new(); }
    let r = t.at(KEY);
    let tests = strings(r.at("tests"));
    format!("Merged over the board's failed check, GitHub's checks green. Reason: {} Failed tests: {}.", stop(r.s("why")), if tests.is_empty() { "none named in its output".to_string() } else { tests.join(", ") })
}
fn stop(s: &str) -> String { let s = one_line(s, 1000); if s.ends_with(['.', '!', '?']) { s } else { format!("{s}.") } }
/// The body of the commit GitHub makes, with those words: the work's commits as GitHub lists them for a squash, then the
/// words. None for any other merge, and for a rebase, which makes no commit of its own.
pub fn commit_body(t: &Obj, root: &Path, head: &str, how: &str) -> Option<String> {
    let said = said(t);
    if said.is_empty() || how == "rebase" { return None; }
    let work = if how == "squash" { git_out(root, &["log", "--reverse", "--no-merges", "--format=* %s%n%n%b", &format!("refs/remotes/origin/{}..{head}", sync::main_branch(root, t))]).unwrap_or_default() } else { t.t("title") };
    Some(format!("{}\n\n{said}", work.trim()).trim().to_string())
}
