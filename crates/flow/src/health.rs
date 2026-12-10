//! Health checks set by you (`health.checks`): commands the keeper runs on this machine at most every 15 minutes, away
//! from its tick (a job of their own, each with a time limit, so a command that hangs holds nothing up). What each one
//! last did is kept in the data folder (`health.json`); one that has failed (an exit code other than 0) for more than
//! an hour is an incident: a line of the system banner here, and on every board that shows this machine (remote.rs).
//! The board ships no check of its own.
use crate::clock::now;
use crate::json::*;
use crate::store::files::{data_dir, read_obj, with_lock_wait, write_json};
use crate::store::settings::lookup::setting_text;
use std::cell::RefCell;
use std::path::PathBuf;

/// How often one command runs at most.
pub const EVERY: i64 = 15 * 60_000;
/// How long a command may fail before it is an incident.
pub const AFTER: i64 = 60 * 60_000;
/// How long one command may run before it is stopped (and counts as failed).
const TIMEOUT_MS: u64 = 60_000;

fn file() -> PathBuf { data_dir().join("health.json") }
/// The commands of `health.checks`, in its order: separated by commas, `none` for none.
pub fn checks() -> Vec<String> {
    let v = setting_text("health.checks", None);
    if v.trim().is_empty() || v.trim().eq_ignore_ascii_case("none") { return vec![]; }
    v.split(',').map(|c| c.trim().to_string()).filter(|c| !c.is_empty()).collect()
}
fn records() -> Obj { read_obj(&file()).unwrap_or_default() }
/// What one run of `cmd` did, kept: passed, or failed with the first line it printed. A failure keeps the moment the
/// command started failing (`since`) until it passes again.
pub fn record(cmd: &str, ok: bool, line: &str, at: i64) {
    let _ = with_lock_wait("health", 5000, || {
        let mut all = records();
        let was = all.at(cmd).clone();
        let since = if ok { Value::Null } else if was.at("since").is_number() { was.at("since").clone() } else { json!(at) };
        all.put(cmd, json!({ "at": at, "ok": ok, "line": if ok { String::new() } else { line.trim().to_string() }, "since": since }));
        // Commands no longer in the setting are forgotten.
        let now_checks = checks();
        all.retain(|k, _| now_checks.contains(k));
        write_json(&file(), &Value::Object(all))
    });
}
/// The commands to run now: never run, or last run `EVERY` ago or more.
pub fn due(at: i64) -> Vec<String> {
    let all = records();
    checks().into_iter().filter(|c| { let r = all.at(c); !r.at("at").is_number() || at - r.i("at") >= EVERY }).collect()
}
/// The incidents: each command of the setting that has failed for more than an hour, `{cmd, line, since}`.
pub fn incidents(at: i64) -> Vec<Value> {
    let all = records();
    checks().into_iter().filter_map(|c| { let r = all.at(&c); (r.at("since").is_number() && at - r.i("since") > AFTER).then(|| json!({ "cmd": c, "line": r.at("line"), "since": r.at("since") })) }).collect()
}

thread_local! { static RUN: RefCell<Option<Box<dyn Fn(&str) -> (bool, String)>>> = const { RefCell::new(None) }; }
/// Tests only: what running a command answers, instead of running it (None: run it for real).
pub fn fake_run(f: Option<Box<dyn Fn(&str) -> (bool, String)>>) { RUN.with(|r| *r.borrow_mut() = f); }
/// One command run by `sh -c`, at most `TIMEOUT_MS`: whether it passed, and the first line it printed (its output,
/// else its errors).
fn run(cmd: &str) -> (bool, String) {
    if let Some(r) = RUN.with(|r| r.borrow().as_ref().map(|f| f(cmd))) { return r; }
    use std::process::{Command, Stdio};
    let dir = std::env::temp_dir().join(format!("herdr-projects-health-{}", std::process::id()));
    let _ = std::fs::create_dir_all(&dir);
    let (out, err) = (dir.join("out"), dir.join("err"));
    let (Ok(o), Ok(e)) = (std::fs::File::create(&out), std::fs::File::create(&err)) else { return (false, "could not run it".into()) };
    let Ok(mut child) = Command::new("sh").args(["-c", cmd]).stdin(Stdio::null()).stdout(o).stderr(e).spawn() else { return (false, "could not run it".into()) };
    let until = std::time::Instant::now() + std::time::Duration::from_millis(TIMEOUT_MS);
    let ok = loop {
        if let Ok(Some(st)) = child.try_wait() { break Some(st.success()); }
        if std::time::Instant::now() > until { let _ = child.kill(); let _ = child.wait(); break None; }
        std::thread::sleep(std::time::Duration::from_millis(100));
    };
    let first = |p: &PathBuf| std::fs::read_to_string(p).unwrap_or_default().lines().map(str::trim).find(|l| !l.is_empty()).unwrap_or("").to_string();
    let line = [first(&out), first(&err)].into_iter().find(|l| !l.is_empty()).unwrap_or_default();
    let _ = std::fs::remove_dir_all(&dir);
    match ok { Some(ok) => (ok, line), None => (false, format!("still running after {}s, stopped", TIMEOUT_MS / 1000)) }
}
/// The job (`run health -`): every command due, run one after the other, each result kept.
pub fn run_due() {
    // One run at a time: a second job started while the first still runs finds the lock taken and ends.
    let _ = with_lock_wait("health-run", 0, || {
        for c in due(now()) {
            let (ok, line) = run(&c);
            record(&c, ok, &crate::shown::words::brief(&line, 160, "…"), now());
        }
        Ok(())
    });
}
/// The keeper's look, once a second: the job is started when a command is due, never twice at once.
pub fn pass() {
    if due(now()).is_empty() || !crate::store::marks::due("health", 30_000) { return; }
    if crate::runner::inline() { crate::runner::JOBS.with(|j| j.borrow_mut().push(("health".into(), "-".into(), vec![]))); } else { crate::housekeeping::spawn_loose(&["run", "health", "-"]); }
}
