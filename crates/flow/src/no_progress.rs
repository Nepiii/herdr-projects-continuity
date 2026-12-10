//! A task whose agent works with no progress: herdr shows its agent at work, and for `board.noProgressAfter` (45
//! minutes) no file changed in its worktree, no commit and no report. Its row says so and it moves to **needs you**;
//! nothing is sent to its agent and nothing stops it. Measured by the keeper's tick, at most once a minute a task (the
//! mark of its worktree: HEAD, and each changed file with its size and time of change, what git ignores left out),
//! shown by state.rs. Time the machine slept starts the count again. docs/no-progress.md.
use crate::json::*;
use crate::store::tasks::{update_wait, Change};
use std::collections::HashMap;
use std::hash::{Hash, Hasher};
use std::path::Path;
use std::sync::{LazyLock, Mutex};

/// The start of its row's words.
pub const REASON: &str = "Working, no progress";
/// How often a task's worktree is looked at.
pub const EVERY: i64 = 60_000;
/// How long with no progress (ms); 0: never said.
pub fn after() -> i64 { crate::store::settings::values::ms(crate::store::settings::lookup::setting("board.noProgressAfter", None).as_str().unwrap_or("")) }

/// When each worktree was last looked at: the time, and the time the machine was awake (measured.rs), in ms.
static SEEN: LazyLock<Mutex<HashMap<String, (i64, i64)>>> = LazyLock::new(Default::default);

/// A task whose progress is measured: its own agent at work on it, in a worktree of this machine; never a chat, whose
/// agent talks with you.
fn measured(t: &Obj) -> bool { t.s("stage") == "working" && crate::flow::task::is_agent_task(t) && !t.b("archivedAt") && !t.b("host") && t.b("worktree") && !crate::chat_only::is_chat(t) }

/// What progress changes: HEAD, the files git sees changed and those of the task's report folder (research.rs), each
/// with its size and time of change. None: git cannot say.
fn mark_of(dir: &Path, reports: &Path) -> Option<String> {
    let head = crate::store::repos::git_out(dir, &["rev-parse", "HEAD"]).ok()?;
    // Not trimmed: each entry starts with its two letters of state, the first of them often a space. No optional lock:
    // the agent's own git commands never find the index locked by this look.
    let out = std::process::Command::new("git").args(["--no-optional-locks", "status", "--porcelain=v1", "-z", "--untracked-files=all"]).current_dir(dir).stdin(std::process::Stdio::null()).stderr(std::process::Stdio::null()).output().ok().filter(|o| o.status.success())?;
    let status = String::from_utf8_lossy(&out.stdout);
    let mut h = std::collections::hash_map::DefaultHasher::new();
    head.hash(&mut h);
    let mut fields = status.split('\0');
    while let Some(entry) = fields.next() {
        let Some(path) = entry.get(3..).filter(|p| !p.is_empty()) else { continue };
        entry.hash(&mut h);
        std::fs::symlink_metadata(dir.join(path)).ok().map(|m| (m.len(), m.modified().ok())).hash(&mut h);
        // A rename or a copy: its old path follows, with no letters of state.
        if entry.get(..2).is_some_and(|xy| xy.contains(['R', 'C'])) { fields.next().hash(&mut h); }
    }
    files_of(reports, 3, &mut h);
    Some(format!("{:016x}", h.finish()))
}

/// The files of a folder and of those in it, `depth` deep, each with its size and time of change.
fn files_of(dir: &Path, depth: u32, h: &mut impl Hasher) {
    let Ok(list) = std::fs::read_dir(dir) else { return };
    let mut list: Vec<_> = list.filter_map(|e| e.ok()).collect();
    list.sort_by_key(|e| e.file_name());
    for e in list {
        let Ok(m) = e.metadata() else { continue };
        e.file_name().hash(h);
        (m.len(), m.modified().ok()).hash(h);
        if m.is_dir() && depth > 0 { files_of(&e.path(), depth - 1, h); }
    }
}
/// Run by the keeper's tick: each task at work gets the mark of its worktree; a new mark, or a sleep of the machine since
/// the last look, starts the count again from now.
pub fn tick(rows: &[Obj], now: i64) {
    if after() == 0 { return; }
    let awake = crate::agents::measured::awake() / 1_000_000;
    for t in rows.iter().filter(|t| measured(t)) {
        let key = t.t("worktree");
        let last = SEEN.lock().unwrap().get(&key).copied();
        if last.is_some_and(|(at, _)| now - at < EVERY) { continue; }
        SEEN.lock().unwrap().insert(key.clone(), (now, awake));
        let slept = last.is_some_and(|(at, aw)| (now - at) - (awake - aw) > EVERY);
        let Some(mark) = mark_of(Path::new(&key), &crate::research::report_folder(t)) else { continue };
        let _ = update_wait(t.s("id"), 300, |c| {
            let p = c.at("progress");
            if !measured(c) || (!slept && p.s("mark") == mark && p.i("report") == c.i("reportSeq")) { return Ok(Change::Keep); }
            c.put("progress", json!({ "mark": mark, "at": now, "report": c.i("reportSeq") }));
            Ok(Change::Write)
        });
    }
}

/// How long the task's agent has worked with no progress, when that is longer than `board.noProgressAfter`. A report
/// or a turn set going since the last mark counts as progress, and so does its going back to work after a rest (when
/// herdr first saw it at work); a task never measured never shows it.
pub fn stalled_for(t: &Obj, now: i64) -> Option<i64> {
    let after = after();
    let p = t.at("progress");
    if after == 0 || !p.is_object() || p.i("report") != t.i("reportSeq") { return None; }
    let l = t.at("last");
    let back = if l.s("status") == "working" { l.i("seqAt") } else { 0 };
    let since = [p.i("at"), t.i("armedAt"), t.i("startedAgentAt"), t.i("workAt"), back].into_iter().max().unwrap_or(0);
    (since > 0 && now - since > after).then(|| now - since)
}
/// Its row's words.
pub fn words(age: i64) -> String { format!("{REASON} for {}: no file changed, no commit, no report", crate::shown::words::age(age)) }
