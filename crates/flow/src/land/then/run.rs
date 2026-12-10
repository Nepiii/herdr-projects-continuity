//! One run of the after-merge step: its commands, one after the other, on the merge's commit, in a clean worktree of
//! the board's own (`data/merge-then/<repo>`), one run at a time in a repo. Each command's output, and its standard
//! output alone (the receipt, when it is one), is kept as the step's proof under the task (`artifacts/merge-then/<n>/`,
//! with `proof.json`), and its path is noted on the task. The first command that does not give done ends the run.
use super::decide::step_at;
use crate::delegate::worktree::copy_includes;
use crate::finish::shared::ms as env_ms;
use crate::json::*;
use crate::runner::sh_code;
use crate::store::files::{artifacts_dir, data_dir, hold_lock, write_atomic};
use crate::store::repos::{folder_of, git_out, git_slow};
use crate::store::settings::lookup::work;
use crate::store::settings::values::list_of;
use crate::store::tasks::Task;
use std::path::{Path, PathBuf};

/// How long a run waits for the one before it in its repo.
const TURN_MS: i64 = 24 * 3_600_000;
/// Why the step runs: right after the merge, asked again (`merge-then <id>`), or by itself after another task's step of
/// the repo passed. Only that last one keeps quiet about anything but done.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Mode { Merge, Asked, Auto }
impl Mode { pub fn word(self) -> &'static str { match self { Mode::Merge => "merge", Mode::Asked => "asked", Mode::Auto => "auto" } } }

/// What a run gave: its outcome (`done`, `agent`, `notify`, `wait`), the last command's exit code, the last line it
/// printed (on standard error first), the end of its output, and where the proof is.
#[derive(Clone, Debug, Default)]
pub struct Ran { pub outcome: String, pub code: Option<i32>, pub command: String, pub line: String, pub output: String, pub proof: String, pub ran: bool }
fn said(outcome: &str, line: &str) -> Ran { Ran { outcome: outcome.into(), line: line.into(), output: line.into(), ..Default::default() } }

/// The end of the check on main (main_check.rs) hands on to the step of a task that waits for it. `red`: the check on
/// main did not pass (red, or not run).
pub fn after_main(id: &str, red: bool) {
    let Some(t) = crate::store::tasks::get(id) else { return };
    if t.s("stage") != super::STAGE { return; }
    let Ok(t) = crate::store::tasks::update(id, |t| { if t.s("stage") != super::STAGE { return Ok(crate::store::tasks::Change::Keep); } let m = t.obj_mut("mergeThen"); m.put("job", crate::store::files::marker()); m.put("main", if red { "red" } else { "green" }); Ok(crate::store::tasks::Change::Write) }) else { return };
    go(&t, Mode::Merge, red);
}
/// The check on main of a task's merge has started: `merge-then` waits for it to hand over (again.rs).
pub fn main_started(id: &str) {
    let _ = crate::store::tasks::update(id, |t| { if t.s("stage") != super::STAGE || t.at("mergeThen").s("main") != "pending" { return Ok(crate::store::tasks::Change::Keep); } t.obj_mut("mergeThen").put("mainJob", crate::store::files::marker()); Ok(crate::store::tasks::Change::Write) });
}
/// The last line a command printed, standard error first.
fn last_line(err: &str, out: &str) -> String {
    let last = |s: &str| s.lines().rev().map(str::trim).find(|l| !l.is_empty()).map(String::from);
    last(err).or_else(|| last(out)).unwrap_or_default()
}
/// The step of a task, run on its merge's commit; under the repo's turn, which `go` holds.
fn run(t: &Task, mode: Mode, red: bool) -> Ran {
    let root = folder_of(t.s("id"));
    let commit = t.at("mergeThen").t("commit");
    // In doubt it waits for you, with the reason: never done without a run or a commit here that names no step.
    if !matches!(commit.len(), 40 | 64) || !commit.bytes().all(|b| b.is_ascii_hexdigit()) { return said("wait", "commit de fusion inconnu : l'étape après fusion n'a pas été lancée"); }
    let step = match step_at(&root, &commit) { Ok(Some(s)) => s, Err(d) => return said("wait", &d.why), Ok(None) => return Ran { outcome: "done".into(), line: "aucune étape après fusion à ce commit".into(), ..Default::default() } };
    // Run again (by hand or by itself), the check on main is asked again where the step waits for it to pass.
    let red = if mode == Mode::Merge { red } else { step.main_red_stops && !crate::land::main_check::green_at(t, &commit) };
    if red && step.main_red_stops { return said("notify", "main rouge : l'étape après fusion n'a pas été lancée (mainRed stop)"); }
    let dir = data_dir().join("merge-then").join(t.s("repo"));
    remove(&root, &dir);
    let r = in_worktree(t, &root, &dir, &commit, &step, mode);
    remove(&root, &dir);
    r
}
fn in_worktree(t: &Task, root: &Path, dir: &Path, commit: &str, step: &crate::store::settings::then::Then, mode: Mode) -> Ran {
    let at = dir.display().to_string();
    if let Err(e) = git_slow(root, &["worktree", "add", "--detach", &at, commit], 120000) { return said("notify", &format!("worktree de l'étape après fusion : {}", crate::finish::shared::first_line(&e.msg))); }
    copy_includes(root, dir, &list_of(work(Some(t)).at("workspace.include")));
    let n = t.at("mergeThen").i("runs") + 1;
    let proof = artifacts_dir(t.s("id")).join("merge-then").join(n.to_string());
    let _ = std::fs::remove_dir_all(&proof);
    let _ = std::fs::create_dir_all(&proof);
    let env = vec![("HERDR_PROJECTS_ID".to_string(), t.t("id")), ("HERDR_PROJECTS_COMMIT".into(), commit.to_string()), ("HERDR_PROJECTS_WORKTREE".into(), at), ("HERDR_PROJECTS_REPO".into(), root.display().to_string())];
    let mut runs: Vec<Value> = vec![];
    let mut r = Ran { outcome: "done".into(), ran: true, ..Default::default() };
    for (i, c) in step.commands.iter().enumerate() {
        let file = proof.join(format!("{}.stdout", i + 1));
        let wrapped = format!("{{ {c}\n}} > '{}'", file.display().to_string().replace('\'', "'\\''"));
        let (o, code) = sh_code(&wrapped, dir, &env, step.timeout_ms as f64 / 60000.0, None, None, None);
        let out = std::fs::read_to_string(&file).unwrap_or_default();
        let _ = write_atomic(&proof.join(format!("{}.stderr", i + 1)), o.out.as_bytes());
        let receipt = serde_json::from_str::<Value>(out.trim()).ok().filter(|v| v.is_object()).map(|_| file.display().to_string());
        let outcome = step.outcome(code).to_string();
        runs.push(json!({ "command": c, "code": code, "outcome": outcome, "stdout": file.display().to_string(), "stderr": proof.join(format!("{}.stderr", i + 1)).display().to_string(), "receipt": receipt }));
        r = Ran { outcome, code, command: c.clone(), line: last_line(&o.out, &out), output: [out.trim(), o.out.trim()].into_iter().filter(|s| !s.is_empty()).collect::<Vec<_>>().join("\n"), proof: String::new(), ran: true };
        if r.outcome != "done" { break; }
    }
    let file = proof.join("proof.json");
    let p = json!({ "repo": t.s("repo"), "task": t.s("id"), "commit": commit, "run": n, "why": mode.word(), "at": crate::clock::now(), "result": r.outcome, "commands": runs });
    let _ = write_atomic(&file, serde_json::to_string_pretty(&p).unwrap_or_default().as_bytes());
    r.proof = file.display().to_string();
    let _ = git_out(root, &["worktree", "prune"]);
    r
}
fn remove(root: &Path, dir: &PathBuf) {
    let _ = git_out(root, &["worktree", "remove", "--force", &dir.display().to_string()]);
    let _ = std::fs::remove_dir_all(dir);
    let _ = git_out(root, &["worktree", "prune"]);
}
/// One runner of the step, `t` the task as it found it: under the repo's turn, held from the run to its outcome
/// written (its receipt on the task included), it runs only if no other runner ran this step since; one that did
/// leaves this one nothing to do, so each run has its one proof.
pub fn go(t: &Task, mode: Mode, red: bool) {
    let root = folder_of(t.s("id"));
    let passed = {
        let Ok(_turn) = hold_lock(&format!("mergethen:{}", root.display()), env_ms("HERDR_PROJECTS_MAIN_TURN_MS", TURN_MS)) else {
            super::outcome::apply(t.s("id"), &said("notify", "une autre étape après fusion du dépôt n'a pas fini à temps"), mode, t.s("stage"));
            return;
        };
        let now = crate::store::tasks::get(t.s("id"));
        if now.as_ref().is_none_or(|n| n.s("stage") != t.s("stage") || n.at("mergeThen").i("runs") != t.at("mergeThen").i("runs") || n.at("mergeThen").at("proof") != t.at("mergeThen").at("proof")) { return; }
        let r = run(t, mode, red);
        super::outcome::apply(t.s("id"), &r, mode, t.s("stage"))
    };
    if let Some(done) = passed { super::again::after_done(&done); }
}
