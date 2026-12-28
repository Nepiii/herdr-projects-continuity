//! What the full check of a task just proved, so that the check on main after its merge (main_check.rs) is not run again
//! on the very same content: the git tree it passed on, main as it had taken it in, and its command. It is kept only in
//! the memory of the runner that ran the check (`Guard::checked`) and handed to the job of the check on main on its
//! command line, never through a file: a merge another runner makes knows nothing of it, and main is checked.
use super::main_check::Made;
use crate::flow::git::head_of;
use crate::json::*;
use crate::runner::Guard;
use crate::store::repos::{git_ok, git_out};
use crate::store::tasks::Task;
use crate::sync::Synced;
use std::path::Path;

/// How many arguments of the job say what was merged (`Made`): the proof's come after them.
pub const MADE_ARGS: usize = 4;
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Proof { pub tree: String, pub main: String, pub with: String }
impl Proof {
    pub fn args(&self) -> [&str; 3] { [&self.tree, &self.main, &self.with] }
    /// From the job's arguments; None when one is missing or empty.
    pub fn of_args(extra: &[String]) -> Option<Proof> {
        let [tree, main, with] = extra.get(MADE_ARGS..)? else { return None };
        (![tree, main, with].iter().any(|s| s.is_empty())).then(|| Proof { tree: tree.clone(), main: main.clone(), with: with.clone() })
    }
}
/// What the full check `with` proved by passing in `tree`, which stood at `before` when it began. None when main was not
/// taken in, or when the files are not those of that commit any more (the check, or the agent meanwhile, changed some).
pub fn passed(tree: &Path, before: &str, with: &str, synced: Option<&Synced>) -> Option<Proof> {
    let r = synced.filter(|r| ["current", "merged"].contains(&r.status) && !r.target.is_empty())?;
    if before.is_empty() || head_of(tree) != before || !git_out(tree, &["status", "--porcelain"]).ok()?.is_empty() { return None; }
    Some(Proof { tree: git_out(tree, &["rev-parse", &format!("{before}^{{tree}}")]).ok()?, main: r.target.clone(), with: with.to_string() })
}
/// What this runner's own check proved of the merge it makes of `t`; nothing for one approved `--anyway`.
pub fn of<'a>(g: &'a Guard, t: &Task) -> Option<&'a Proof> {
    let i = t.at("mergeIntent");
    g.checked.as_ref().filter(|_| !i.b("anyway") && !i.b("forced"))
}
/// The merge made exactly what `p` proved: the same files, onto the same main, with `now` the same command. Anything git
/// cannot say is a no.
pub fn same(root: &Path, m: &Made, now: &str, p: &Proof) -> bool {
    now == p.with && rev(root, &format!("{}^{{tree}}", m.commit)) == p.tree && onto(root, m, &p.main)
}
fn rev(root: &Path, what: &str) -> String { git_out(root, &["rev-parse", "--verify", "--quiet", what]).unwrap_or_default() }
/// Whether the branch stood at `main` right before the merge. The board knows it of its own merges; of GitHub's, the
/// commits say it: the first parent of a squash or a merge commit, and under a rebase the task's own commits, in their
/// order and with nobody else's among them.
fn onto(root: &Path, m: &Made, main: &str) -> bool {
    if !m.base.is_empty() { return m.base == main; }
    if rev(root, &format!("{}^1", m.commit)) == main { return true; }
    if m.head.is_empty() || !git_ok(root, &["merge-base", "--is-ancestor", main, m.commit]) { return false; }
    if git_out(root, &["rev-list", "--merges", "--count", &format!("{main}..{}", m.commit)]).ok().as_deref() != Some("0") { return false; }
    let brought = |to: &str| git_out(root, &["log", "--no-merges", "--topo-order", "--format=%an%n%ae%n%at%n%B", &format!("{main}..{to}")]).unwrap_or_default();
    let made = brought(m.commit);
    !made.is_empty() && made == brought(m.head)
}
