//! Where the next review starts after one that passed: the commit it passed on, so the reviewer reads only what changed
//! since. None (the whole change, as before) when main was merged in since then, or that commit is not under HEAD.
use crate::gate::passes;
use crate::json::*;
use crate::store::repos::git_out;
use crate::store::reviews::review_history;
use std::path::Path;

/// The commit the last review passed on, when the review now starting may read only `git diff <since>..HEAD`: that
/// review was the last one, its commit is an ancestor of `head` and not `head` itself, and no merge commit lies between
/// them (a merge of main would put main's own changes into the diff).
pub fn since_of(t: &Obj, head: &str) -> Option<String> {
    let last = review_history(t).into_iter().last()?;
    if last.b("error") || !last.b("head") || !passes(&last) { return None; }
    let since = last.t("head");
    let tree = Path::new(t.s("worktree"));
    if head.is_empty() || since == head || t.s("worktree").is_empty() || !tree.exists() { return None; }
    if git_out(tree, &["merge-base", "--is-ancestor", &since, head]).is_err() { return None; }
    let merges = git_out(tree, &["rev-list", "--merges", &format!("{since}..{head}")]).ok()?;
    merges.is_empty().then_some(since)
}
