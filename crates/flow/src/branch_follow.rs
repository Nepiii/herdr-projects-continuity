//! A task's branch following `workspace.branch` changed on the way: the board adopts the branch the worktree is
//! already on, or renames the old one (git branch -m), before its next push. No commit is lost, and a branch already
//! pushed under the old name is left at origin, said in the task's details (`branchFollowed`).
use crate::clock::now;
use crate::delegate::worktree::{branch_stem, free_branch};
use crate::err::Res;
use crate::json::*;
use crate::store::repos::{branch_of, folder_of, git_out};
use std::path::Path;

/// What following the setting does to a task: take the branch its worktree is on, or rename its own one.
#[derive(Debug, PartialEq)]
pub enum Plan { Adopt { from: String, to: String }, Rename { from: String, to: String } }

/// What the board would do now, without doing it. Only after `set workspace.branch … --task` (`branchSet`): a branch
/// named otherwise (an attempt picked, a title changed, a `-2`) is left as it is. None: the branch is the setting's, or the task is landed, has no
/// worktree, is a pull request taken over (its branch is that pull request's), or its worktree is on a third branch.
pub fn plan(t: &Obj) -> Option<Plan> {
    if !t.b("branchSet") || !t.b("worktree") || !t.b("branch") || t.b("merged") || t.b("archivedAt") || ["done", "dropped"].contains(&t.s("stage")) || crate::from_pr::is(t) { return None; }
    let tree = Path::new(t.s("worktree"));
    if !tree.is_dir() { return None; }
    let (from, want) = (t.t("branch"), branch_stem(t));
    if want.is_empty() || want == from { return None; }
    let on = branch_of(tree);
    if on == want { return Some(Plan::Adopt { from, to: want }); }
    if on != from { return None; }
    // A name another branch already holds gets its `-2`, as a fresh worktree's would.
    let to = if git_out(tree, &["rev-parse", "--verify", &format!("refs/heads/{want}")]).is_ok() { free_branch(&folder_of(t.s("id")), t) } else { want };
    Some(Plan::Rename { from, to })
}
/// Does what `plan` says, and returns the task's patch: its new branch, its old pull request let go of (the board opens
/// or finds the new branch's own at its push), and the note its details show.
pub fn follow(t: &Obj) -> Res<Option<Obj>> {
    let Some(p) = plan(t) else { return Ok(None) };
    let tree = Path::new(t.s("worktree"));
    let (how, from, to) = match p {
        Plan::Adopt { from, to } => ("adopted", from, to),
        Plan::Rename { from, to } => { git_out(tree, &["branch", "-m", &from, &to])?; ("renamed", from, to) }
    };
    let pushed = git_out(tree, &["rev-parse", "--verify", &format!("refs/remotes/origin/{from}")]).is_ok();
    let mut note = if how == "adopted" { format!("workspace.branch changed: the task now goes on with {to}, the branch its worktree is on (it was {from}).") }
        else { format!("workspace.branch changed: the task's branch {from} was renamed {to}, with all its commits.") };
    if pushed { note.push_str(&format!(" {from} was already pushed to origin under that name and is left there, not deleted: remove it with git push origin --delete {from} once it is of no use.")); }
    if t.b("pr") { note.push_str(&format!(" Its pull request {} is on {from}: the board goes on with {to}'s own, and leaves that one as it is (close it if it is of no use).", t.s("pr"))); }
    let mut patch = obj(json!({ "branch": to, "branchFollowed": { "how": how, "from": from, "to": to, "pushed": pushed, "note": note, "at": now() }, "branchSet": null }));
    if t.b("pr") { for k in ["pr", "prHead", "prSeen", "prState"] { patch.put(k, Value::Null); } patch.put("closesOnPr", json!([])); }
    Ok(Some(patch))
}
/// The board's command that settles a worktree on another branch than the task's: `workspace.branch` set to that
/// branch, the task's number in it as `{n}`, then a retry. None for a branch without the task's number: no pattern
/// names it (one needs `{n}` or `{key}`).
pub fn command_for(t: &Obj, on: &str) -> Option<String> {
    let n = t.t("n");
    let i = on.rfind(n.as_str()).filter(|_| !n.is_empty())?;
    let pattern = format!("{}{{n}}{}", &on[..i], &on[i + n.len()..]);
    Some(format!("herdr-projects set workspace.branch '{pattern}' --task {0}, then herdr-projects retry {0}", crate::store::keys::say_id(t.s("id"), &crate::store::keys::repo_keys())))
}
