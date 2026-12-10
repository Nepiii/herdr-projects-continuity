//! Whether a merge owes the after-merge step, decided before the task is written as merged, so that no task waiting
//! for it (`--after`) ever sees it done in between: the step the merged commit's own `.herdr-projects.json` names, and
//! a task's work that touches its paths (or one whose step is still owed from an earlier merge). In doubt (the commit
//! not in the clone, its file not readable, a path not named), the step is owed: it is never skipped.
use super::STAGE;
use crate::json::*;
use crate::store::repos::{git_ok, git_out, git_slow};
use crate::store::settings::places::{repo_file, OLD_REPO_FILE, REPO_FILE};
use crate::store::settings::then::{of, Then, NAME};
use crate::store::tasks::Task;
use std::path::Path;

/// Why the step's merge commit says nothing sure: it is not in the clone (`absent`), or what its file says of the step
/// cannot be read.
pub struct Doubt { pub why: String, pub absent: bool }
fn here(root: &Path, c: &str) -> bool { !c.is_empty() && git_ok(root, &["cat-file", "-e", &format!("{c}^{{commit}}")]) }
/// The step a commit's own file names, None when it names none: the step proven needless there. A commit not in the
/// clone once fetched, or a file that cannot be read (not JSON, not an object, a `merge.then` that is not one), is a
/// doubt, never no step. Read from the file alone, never from a setting of yours or of the task.
pub fn step_at(root: &Path, commit: &str) -> Result<Option<Then>, Doubt> {
    if commit.is_empty() { return Err(Doubt { why: "commit de fusion inconnu : l'étape après fusion n'a pas été lancée".into(), absent: true }); }
    if !here(root, commit) { let _ = git_slow(root, &["fetch", "origin"], 60000); }
    if !here(root, commit) { return Err(Doubt { why: format!("commit {commit} introuvable dans le clone : l'étape après fusion n'a pas été lancée"), absent: true }); }
    let (facts, refused) = repo_file(root, Some(commit));
    if let Some(why) = refused.into_iter().find(|p| p.contains(NAME) || p.contains("nothing in it counts")) { return Err(Doubt { why, absent: false }); }
    // A file that is there is absent only when it does not exist: empty or blank, it says nothing sure. Only the
    // first one read counts, as for the settings (places.rs).
    if facts.is_empty() { if let Some(f) = [REPO_FILE, OLD_REPO_FILE].into_iter().find(|f| git_ok(root, &["cat-file", "-e", &format!("{commit}:{f}")]) && git_out(root, &["show", &format!("{commit}:{f}")]).unwrap_or_default().trim().is_empty()) { return Err(Doubt { why: format!("{f} vide au commit {commit} : l'étape après fusion n'a pas été lancée"), absent: false }); } }
    Ok(of(facts.at(NAME)))
}
/// The merge commit is not here: the step is proven needless only by both sides of that merge, the task's merged head
/// here and main as this clone has it, each with a file that names no step and that can be read. A merge of two
/// files that name none names none. The head not here, or either side naming one or unreadable: in doubt, owed.
fn needless_without(root: &Path, head: &str) -> bool {
    let main: Vec<&str> = ["origin/HEAD", "HEAD"].into_iter().filter(|c| here(root, c)).collect();
    here(root, head) && !main.is_empty() && [head].into_iter().chain(main).all(|c| matches!(step_at(root, c), Ok(None)))
}
/// The paths of `git diff -z` between two commits, as git's own bytes. None when git cannot say.
fn names(root: &Path, from: &str, to: &str) -> Option<Vec<Vec<u8>>> {
    let out = std::process::Command::new("git").args(["diff", "--name-only", "--no-renames", "--ignore-submodules=none", "-z", from, to]).current_dir(root).stdin(std::process::Stdio::null()).output().ok()?;
    out.status.success().then(|| out.stdout.split(|b| *b == 0).filter(|p| !p.is_empty()).map(<[u8]>::to_vec).collect())
}
/// The files a merge brought: what it changed on the branch it landed on, and the branch's own changes since it left
/// it (a rebase lands several commits). None when git cannot say, or names a path that is no text (in doubt).
fn files(root: &Path, head: &str, commit: &str) -> Option<Vec<String>> {
    let parent = git_out(root, &["rev-parse", "--verify", "--quiet", &format!("{commit}^1")]).ok()?;
    let mut all = names(root, &parent, commit)?;
    if here(root, head) {
        let base = git_out(root, &["merge-base", &parent, head]).ok()?;
        all.extend(names(root, &base, head)?);
    }
    all.into_iter().map(|p| String::from_utf8(p).ok()).collect()
}
/// Whether this merge owes the step. Only a merge commit here whose file names no step, or a work that touches none of
/// its paths, is done at the merge; in doubt (the commit not here, its file not readable, a path not named), it owes it.
pub fn owed(t: &Task, root: &Path, head: &str, commit: &str) -> bool {
    let step = match step_at(root, commit) { Ok(Some(s)) => s, Ok(None) => return false, Err(d) => return !d.absent || !needless_without(root, head) }; // in doubt: owed, never skipped
    if still_owed(t) { return true; }
    match files(root, head, commit) { Some(f) => step.touches(&f), None => true }
}
/// An earlier merge's step did not say done: the next merge of the task runs it, whatever it touches.
pub fn still_owed(t: &Task) -> bool { ["failed", "wait", "running"].contains(&t.at("mergeThen").s("state")) }
/// A round that ends with nothing to land while its step is still owed: the step runs again, on the merge it owes it
/// for, instead of the task being done.
pub fn again(t: &mut Task) {
    t.put("stage", STAGE);
    t.obj_mut("mergeThen").put("state", "running");
    let m = format!("{} · after-merge step runs again", t.s("msg").trim_end_matches('.'));
    t.put("msg", m);
}
/// In the change that writes the task merged: it stands in its after-merge stage instead of done.
pub fn hold(t: &mut Task, commit: &str) {
    // Its runs and the times its output went back to its agent count on across its merges.
    let (runs, sent) = (t.at("mergeThen").i("runs"), t.at("mergeThen").i("sent"));
    t.put("stage", STAGE);
    t.put("mergeThen", json!({ "state": "running", "commit": commit, "runs": runs, "sent": sent, "main": "pending", "at": crate::clock::now() }));
    let m = format!("{} · after-merge step to run", t.s("msg").trim_end_matches('.'));
    t.put("msg", m);
}
