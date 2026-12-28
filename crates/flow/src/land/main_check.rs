//! After a merge, the repo's check (`check.command`) on the commit it made, in a clean worktree of its own. Red, one
//! line goes to `board.notify` with the repo, the commit and the `git revert` that undoes it; nothing is undone, and the
//! task stays done. A check that could not be run is told as well, never taken for green. It is a job of its own that
//! holds no task and no place in the merge line; a repo's checks go one at a time. It is skipped, and counts as passed,
//! when the board just checked that very content (same_content.rs). docs/main-check.md.
use super::same_content::{same, Proof};
use crate::clock::now;
use crate::delegate::worktree::copy_includes;
use crate::err::{Error, Res};
use crate::finish::check_run::PROGRESS_ENV;
use crate::finish::shared::{first_line, ms as env_ms};
use crate::flow::git::{gh, pr_number};
use crate::json::*;
use crate::runner::{detached_sh, sh, spawn_runner};
use crate::store::files::{data_dir, hold_lock};
use crate::store::repos::{folder_of, git_ok, git_out, git_slow};
use crate::store::settings::lookup::{setting_text, work};
use crate::store::settings::places::repo_file;
use crate::store::settings::values::{command_of, list_of, ms};
use crate::store::tasks::{get, update_wait, Change, Task};
use std::path::Path;

/// How long a check waits for the ones before it in its repo.
const TURN_MS: i64 = 24 * 3_600_000;

/// What a merge made: its commit (empty when GitHub did not say) on `branch`, where that stood before it, and the
/// task's commit that was merged (each empty when not known).
#[derive(Default)]
pub struct Made<'a> { pub commit: &'a str, pub branch: &'a str, pub base: &'a str, pub head: &'a str }
/// The branch a pull request was merged into, as GitHub's answer `seen` names it.
pub fn onto(root: &Path, t: &Task, seen: &Value) -> String { if seen.b("baseRefName") { seen.t("baseRefName") } else { crate::sync::main_branch(root, t) } }
/// Called once for each merge. Whether there is a check is the merged commit's to say, so the job looks. `proof`: what
/// the check that the merging runner ran itself proved.
pub fn start(id: &str, m: Made, proof: Option<&Proof>) {
    let mut args = vec![m.commit, m.branch, m.base, m.head];
    if let Some(p) = proof { args.extend(p.args()); }
    spawn_runner("maincheck", id, &args);
}
/// The job (jobs.rs), given what `start` was.
pub fn main_check_job(id: &str, extra: &[String]) {
    let Some(t) = get(id) else { return };
    let root = folder_of(id);
    let at = |i: usize| extra.get(i).map(|s| s.as_str()).unwrap_or("");
    let m = Made { commit: at(0), branch: at(1), base: at(2), head: at(3) };
    super::then::run::main_started(id);
    if Proof::of_args(extra).is_some_and(|p| as_of(&t, &root, m.commit).is_ok_and(|now| same(&root, &m, &check_of(&now), &p))) {
        note(id, m.commit, "skipped", None);
        return super::then::run::after_main(id, false);
    }
    let verdict = green(&t, &root, m.commit);
    match &verdict {
        Ok(None) => {}
        Ok(Some(r)) => note(id, m.commit, if r.ok { "green" } else { "red" }, Some(r.ms)),
        Err(_) => note(id, m.commit, "not run", None),
    }
    match &verdict {
        Ok(r) if passes(r) => {}
        Ok(_) => tell(&t, &format!("{} rouge", m.branch), &format!("commit {} : {}", m.commit, revert(&t, &root, &m))),
        Err(e) => tell(&t, &format!("{} non contrôlé", m.branch), &format!("{} : {}", if m.commit.is_empty() { "commit de fusion inconnu" } else { m.commit }, first_line(&e.msg))),
    }
    super::then::run::after_main(id, !verdict.is_ok_and(|r| passes(&r))); // the after-merge step goes after it (then.rs)
}
/// Kept on the task (`mainCheck`): what became of its merge's check on main, and how long the command ran. A skipped one
/// is said on the task's line.
fn note(id: &str, commit: &str, result: &str, ms: Option<i64>) {
    let _ = update_wait(id, 10000, |t| {
        if t.s("mergeCommit") != commit { return Ok(Change::Keep); }
        t.put("mainCheck", json!({ "commit": commit, "result": result, "ms": ms, "at": now() }));
        let said = skipped(t);
        if !said.is_empty() && super::then::merged(t) { let m = format!("{}{said}", t.s("msg").trim_end_matches('.')); t.put("msg", m); }
        Ok(Change::Write)
    });
}
/// The words for the task's line when the check on main of its last merge was skipped (empty: it was not).
pub fn skipped(t: &Obj) -> &'static str {
    let c = t.at("mainCheck");
    if c.s("result") == "skipped" && c.s("commit") == t.s("mergeCommit") { " · check on main skipped: same files, same main and same command as the check that had just passed" } else { "" }
}
/// The command that undoes all the merge brought: its commit, a merge commit against its first parent (git refuses it
/// without `-m`), and of a rebase each commit, the newest first.
fn revert(t: &Task, root: &Path, m: &Made) -> String {
    let c = m.commit;
    if git_ok(root, &["rev-parse", "--verify", "--quiet", &format!("{c}^2")]) { return format!("git revert {c} -m 1"); }
    let (all, sure) = if m.base.is_empty() { of_pull(t, root, m) } else { (git_out(root, &["log", "--no-merges", "--topo-order", "--format=%H", &format!("{}..{c}", m.base)]).unwrap_or_default().lines().map(String::from).collect(), true) };
    let names = if all.is_empty() { c.to_string() } else { all.join(" ") };
    format!("git revert {names}{}", if sure { "" } else { " (d'autres commits de la PR peuvent rester à annuler)" })
}
/// The commits its pull request brought, as GitHub says it of each from the merge's down, and whether it said so of all.
/// Never one the branch had already.
fn of_pull(t: &Task, root: &Path, m: &Made) -> (Vec<String>, bool) {
    let pr = pr_number(t.s("pr"));
    let (mut all, mut c) = (vec![], m.commit.to_string());
    loop {
        if !m.head.is_empty() && git_ok(root, &["merge-base", "--is-ancestor", &c, m.head]) { break; }
        let r = gh(&["api", &format!("repos/{{owner}}/{{repo}}/commits/{c}/pulls"), "--jq", ".[].number"], root, 60000);
        if r.status != 0 { return (vec![], false); }
        if !r.stdout.lines().any(|n| n.trim() == pr) { break; }
        let up = git_out(root, &["rev-parse", "--verify", "--quiet", &format!("{c}^")]);
        all.push(c);
        match up { Ok(p) => c = p, Err(_) => break }
    }
    let said = !all.is_empty();
    (all, said)
}
/// The task, its repo's file read as the commit has it.
fn as_of(t: &Task, root: &Path, commit: &str) -> Res<Task> {
    if commit.is_empty() { return Err(Error::new("GitHub n'a pas donné le commit")); }
    // A name that moves (HEAD, a branch) is no commit to undo.
    if !matches!(commit.len(), 40 | 64) || !commit.bytes().all(|b| b.is_ascii_hexdigit()) { return Err(Error::new("pas un commit complet")); }
    let there = || git_out(root, &["cat-file", "-e", &format!("{commit}^{{commit}}")]);
    if there().is_err() { git_slow(root, &["fetch", "origin"], 60000)?; there()?; }
    let (file, refused) = repo_file(root, Some(commit));
    let mut now = t.clone();
    now.put("repoFile", file);
    // Nothing sets the check, and something that file says cannot be read: it may be the check.
    if check_of(&now).is_empty() { if let Some(why) = refused.into_iter().next() { return Err(Error::new(why)); } }
    Ok(now)
}
fn check_of(t: &Task) -> String { command_of(&json!(setting_text("check.command", Some(t)))) }
/// Whether the check passes on the commit (or there is none), asked again for a step held by a red main (then/run.rs).
pub fn green_at(t: &Task, commit: &str) -> bool { green(t, &folder_of(t.s("id")), commit).is_ok_and(|r| passes(&r)) }
/// A run of the check: whether it passed, and how long its command took, in milliseconds.
struct Run { ok: bool, ms: i64 }
/// It passed, or there is none.
fn passes(r: &Option<Run>) -> bool { r.as_ref().is_none_or(|r| r.ok) }
/// The check run on the commit, None when there is none; an error when it could not be run.
fn green(t: &Task, root: &Path, commit: &str) -> Res<Option<Run>> {
    let now = match as_of(t, root, commit) {
        Ok(now) => now,
        Err(_) if !git_ok(root, &["cat-file", "-e", &format!("{commit}^{{commit}}")]) && check_of(t).is_empty() => return Ok(None), // a repo without a check, as far as it is known
        Err(e) => return Err(e),
    };
    if check_of(&now).is_empty() { return Ok(None); }
    let _turn = hold_lock(&format!("maincheck:{}", root.display()), env_ms("HERDR_PROJECTS_MAIN_TURN_MS", TURN_MS))?;
    // One folder for a repo: what a run that was cut off left there goes before the next.
    let dir = data_dir().join("main-checks").join(t.s("repo"));
    remove(root, &dir);
    let ran = in_worktree(&now, root, &dir, commit);
    remove(root, &dir);
    ran.map(Some)
}
fn in_worktree(t: &Task, root: &Path, dir: &Path, commit: &str) -> Res<Run> {
    let at = dir.display().to_string();
    git_slow(root, &["worktree", "add", "--detach", &at, commit], 120000)?;
    let ch = work(Some(t));
    copy_includes(root, dir, &list_of(ch.at("workspace.include")));
    let file = data_dir().join(format!("main-check-progress-{}", t.s("repo")));
    let env = vec![("HERDR_PROJECTS_ID".to_string(), t.t("id")), ("HERDR_PROJECTS_WORKTREE".into(), at), ("HERDR_PROJECTS_REPO".into(), root.display().to_string()), (PROGRESS_ENV.into(), file.display().to_string())];
    let setup = command_of(ch.at("workspace.setup"));
    if !setup.is_empty() {
        let s = sh(&setup, dir, &env, 15.0, None, None, None);
        if !s.ok { eprintln!("{}", s.out); return Err(Error::new("workspace.setup a échoué")); }
    }
    let _ = std::fs::remove_file(&file);
    let waiting = || crate::check_progress::read_report(&std::fs::read_to_string(&file).unwrap_or_default()).is_some_and(|r| r.s("state") == "waiting");
    let began = now();
    let r = sh(&command_of(ch.at("check.command")), dir, &env, ms(ch.s("check.timeout")) as f64 / 60000.0, None, None, Some(&waiting));
    let ms = now() - began;
    let _ = std::fs::remove_file(&file);
    if !r.ok { eprintln!("check failed on {commit}\n{}", r.out); } // kept in the task's runner.log
    let teardown = command_of(ch.at("workspace.teardown"));
    if !teardown.is_empty() { sh(&teardown, dir, &env, 5.0, None, None, None); }
    Ok(Run { ok: r.ok, ms })
}
fn remove(root: &Path, dir: &Path) {
    let _ = git_out(root, &["worktree", "remove", "--force", &dir.display().to_string()]);
    let _ = std::fs::remove_dir_all(dir);
    let _ = git_out(root, &["worktree", "prune"]);
}
fn tell(t: &Task, event: &str, what: &str) {
    let how = setting_text("board.notify", None);
    if how == "none" || how == "bell" { return; }
    let title = format!("{event} : {}, {what}", t.s("repo"));
    detached_sh(&how, &[("HERDR_PROJECTS_ID", t.t("id")), ("HERDR_PROJECTS_TITLE", title), ("HERDR_PROJECTS_EVENT", event.into())]);
}
