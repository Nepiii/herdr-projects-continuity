//! A lock Git left on a checkout's index (`index.lock`): waited out for a moment, then described (its file, its size, its
//! age, and whether a running process has it), and a merge the board made in front of one taken back without it. The
//! board never deletes a lock: only a person can tell that it is nobody's.
use crate::store::repos::git_out;
use std::path::{Path, PathBuf};

/// The waits while the index is held before it counts as a lock that stays: under four seconds in all.
pub const WAITS_MS: [u64; 4] = [250, 500, 1000, 2000];
/// What a merge says of a lock, in its title and in what to do next.
pub const TITLE: &str = "the Git index is locked";

/// The checkout's lock file, when there is one now.
pub fn there(tree: &Path) -> Option<PathBuf> {
    let f = tree.join(git_out(tree, &["rev-parse", "--git-path", "index.lock"]).ok()?);
    f.exists().then_some(f)
}
/// The lock that is still there after the waits; None when there is none, or it went.
pub fn stays(tree: &Path) -> Option<PathBuf> {
    let f = there(tree)?;
    for ms in WAITS_MS { crate::clock::pause(ms); if !f.exists() { return None; } }
    Some(f)
}
fn ago(ms: i64) -> String {
    let s = ms.max(0) / 1000;
    if s < 120 { format!("{s} s") } else if s < 7200 { format!("{} min", s / 60) } else if s < 172_800 { format!("{} h", s / 3600) } else { format!("{} days", s / 86400) }
}
/// The processes that have the file open (Linux: /proc; elsewhere `lsof`), and the git commands at work in the checkout.
/// Only this user's processes can be looked at.
fn holders(lock: &Path, tree: &Path) -> Vec<i32> {
    let mut out = crate::herdr::procs::with_open(lock);
    let git = |pid: &i32| crate::herdr::procs::command(*pid as i64).is_some_and(|c| c.split_whitespace().next().and_then(|p| Path::new(p).file_name()).is_some_and(|n| n.to_string_lossy().starts_with("git")));
    out.extend(crate::leftovers::procs::in_folder(tree).into_iter().filter(git));
    out.sort(); out.dedup();
    out
}
/// The lock in words: its file, its size, since when it is there, and who has it.
pub fn describe(lock: &Path, tree: &Path) -> String {
    let what = match std::fs::metadata(lock) {
        Err(_) => "gone meanwhile".to_string(),
        Ok(m) => {
            let at = m.modified().ok().and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok()).map(|d| d.as_millis() as i64).unwrap_or(0);
            format!("{}, made {} ago ({})", if m.len() == 0 { "empty".into() } else { format!("{} bytes", m.len()) }, ago(crate::clock::now() - at), crate::clock::iso(at))
        }
    };
    let held = holders(lock, tree);
    let who = if held.is_empty() { "No running process of this user holds it: the Git command that made it was most likely cut short.".to_string() }
        else { format!("Held by: {}.", held.iter().map(|p| format!("{} (pid {p})", crate::herdr::procs::command(*p as i64).unwrap_or_else(|| "a process".into()))).collect::<Vec<_>>().join(", ")) };
    format!("Lock file: {}\nIt is {what}. {who}\nThe board never deletes a lock.", lock.display())
}
/// What a person does about it.
pub fn next(lock: &Path) -> String { format!("If no Git command is running in that checkout, delete {}", lock.display()) }

/// A merge that did not go through: what Git said, the lock that was in its way (in words, and its file), and whether
/// the checkout is as it was.
pub struct Failed { pub said: String, pub lock: Option<PathBuf>, pub about: String, pub restored: bool }
impl Failed {
    /// What Git said, and the lock when there was one.
    pub fn words(&self) -> String { [self.said.as_str(), self.about.as_str()].into_iter().filter(|s| !s.is_empty()).collect::<Vec<_>>().join("\n\n") }
}
fn in_merge(tree: &Path) -> bool { git_out(tree, &["rev-parse", "-q", "--verify", "MERGE_HEAD"]).is_ok() }
/// In front of a lock that stays, nothing is tried: Git would write MERGE_HEAD first, and fail to take it back.
pub fn before_merge(tree: &Path) -> Result<(), Failed> {
    let Some(l) = stays(tree) else { return Ok(()) };
    Err(Failed { said: String::new(), about: describe(&l, tree), lock: Some(l), restored: !in_merge(tree) })
}
/// Takes back the merge that failed with `said`, in a checkout that was clean and at `before`. A lock that came
/// meanwhile is waited out; with one that stays, the merge is only forgotten (`merge --quit` needs no index), and only
/// where it changed no file yet.
pub fn after_merge(tree: &Path, before: &str, said: String) -> Failed {
    let lock = if git_out(tree, &["merge", "--abort"]).is_err() { stays(tree) } else { None };
    if in_merge(tree) {
        let untouched = || git_out(tree, &["status", "--porcelain", "--untracked-files=no"]).is_ok_and(|s| s.is_empty());
        if lock.is_none() { let _ = git_out(tree, &["merge", "--abort"]); }
        else if untouched() { let _ = git_out(tree, &["merge", "--quit"]); }
    }
    let about = lock.as_ref().map(|l| describe(l, tree)).unwrap_or_default();
    Failed { said, lock, about, restored: crate::flow::git::head_of(tree) == before && !in_merge(tree) }
}
