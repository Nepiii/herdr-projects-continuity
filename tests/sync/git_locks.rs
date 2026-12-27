//! Git and its index lock (`index.lock`): a git command the board stops takes its lock away itself, a git command that
//! only reads takes none, and a merge of main in front of a lock that stays leaves no merge half done and names the lock.
use crate::common;
use common::*;
use serde_json::json;
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};
use sw::actions::{finish_line, talk};
use sw::json::*;

/// A repo where `git add held.slow` holds the index lock, still empty, for as long as nobody stops it: its filter says
/// that it began (`began`) and waits.
fn slow_repo(w: &World) -> PathBuf {
    let dir = w.base.join("slow");
    std::fs::create_dir_all(&dir).unwrap();
    git(&dir, &["init", "-q"]);
    git(&dir, &["config", "filter.slow.clean", &format!("touch '{}'; sleep 60", dir.join("began").display())]);
    std::fs::write(dir.join(".git/info/attributes"), "*.slow filter=slow\n").unwrap();
    std::fs::write(dir.join("held.slow"), "x\n").unwrap();
    dir
}
fn until(done: impl Fn() -> bool) -> bool { let end = Instant::now() + Duration::from_secs(20); while Instant::now() < end { if done() { return true; } std::thread::sleep(Duration::from_millis(10)); } done() }
fn lock_of(tree: &Path) -> PathBuf { tree.join(git(tree, &["rev-parse", "--git-path", "index.lock"])) }
fn merging(tree: &Path) -> bool { common::worktrees::git(tree, &["rev-parse", "-q", "--verify", "MERGE_HEAD"]).is_ok() }

#[test]
fn real_programs_a_repo_command_the_board_stops_leaves_no_index_lock() {
    let w = world();
    let dir = slow_repo(&w);
    let lock = dir.join(".git/index.lock");
    let (seen, began) = (std::cell::Cell::new(false), dir.join("began"));
    // Superseded once git holds the lock, as a newer turn stops the check of the one before.
    let alive = || { if began.exists() { seen.set(lock.exists()); } !began.exists() };
    let r = sw::runner::sh("git add held.slow; true", &dir, &[], 1.0, Some(&alive), None, None);
    assert!(r.aborted, "{}", r.out);
    assert!(seen.get(), "git held the lock when it was stopped");
    assert!(!lock.exists(), "the stopped git left its index.lock");
}

#[test]
fn real_programs_a_git_command_stopped_at_its_time_leaves_no_index_lock() {
    let w = world();
    let dir = slow_repo(&w);
    let (status, _, said) = sw::store::repos::git_full(&dir, &["add", "held.slow"], 2000);
    assert_eq!(status, -1); assert!(said.contains(sw::store::repos::TIMED_OUT), "{said}");
    assert!(dir.join("began").exists(), "git was at work when it was stopped");
    assert!(!dir.join(".git/index.lock").exists(), "the stopped git left its index.lock");
}

#[test]
fn real_programs_a_runner_that_is_told_to_stop_leaves_no_index_lock_and_ends_what_it_ran() {
    // A job whose own git runs in the runner's process group, as every git the board runs by itself does.
    let w = world_with(Opts { repo: true, settings: json!({ "health.checks": "git add held.slow" }), ..Default::default() });
    let dir = slow_repo(&w);
    let lock = dir.join(".git/index.lock");
    let mut c = std::process::Command::new(env!("CARGO_BIN_EXE_herdr-projects"));
    c.args(["run", "health", "-"]).current_dir(&dir).env_remove("HERDR_PROJECTS_INLINE").env("HERDR_BIN_PATH", "/bin/false").stdin(std::process::Stdio::null()).stdout(std::process::Stdio::null()).stderr(std::process::Stdio::null());
    sw::runner::detach(&mut c);
    let mut child = c.spawn().unwrap();
    let pid = child.id() as i32;
    let held = until(|| dir.join("began").exists() && lock.exists());
    unsafe { libc::kill(-pid, libc::SIGTERM); }
    let _ = child.wait();
    assert!(held, "the runner's git held the lock");
    assert!(until(|| unsafe { libc::kill(-pid, 0) } != 0), "something of the runner's still runs");
    assert!(!lock.exists(), "the runner's git left its index.lock");
}

#[test]
fn a_status_the_board_reads_never_writes_the_index() {
    let w = world();
    // The same content under a new time: a plain `git status` would lock the index to note it.
    let f = std::fs::File::options().write(true).open(w.root.join("a.txt")).unwrap();
    f.set_modified(std::time::SystemTime::now() - Duration::from_secs(3600)).unwrap();
    let index = w.root.join(".git/index");
    let before = std::fs::read(&index).unwrap();
    assert_eq!(sw::store::repos::git_out(&w.root, &["status", "--porcelain"]).unwrap(), "");
    assert_eq!(sw::store::repos::git_full(&w.root, &["status", "--porcelain"], 60000).0, 0);
    sw::task_plan::git_read(&w.root, &["status", "--porcelain"]).unwrap();
    assert!(std::fs::read(&index).unwrap() == before, "the index was written by a read");
}

/// A task whose agent asked first, so that main has moved when its work is finished.
fn behind(w: &World) -> String {
    w.script(json!({ "worker": [{ "note": "Which one?" }, { "files": { "f.txt": "v1\n" }, "commit": "v1", "note": "Did v1." }] }));
    let id = w.add("Behind a lock");
    delegate(&id);
    assert_eq!(settle(&id).s("stage"), "asks");
    std::fs::write(w.root.join("g.txt"), "from main\n").unwrap(); git(&w.root, &["add", "-A"]); git(&w.root, &["commit", "-qm", "main"]);
    talk::tell(&id, "The first one.", false).unwrap();
    id
}
/// `settle` with the worktree's index locked once the agent's own commit is made, before the board's finish job runs.
fn settle_locked(id: &str) -> PathBuf {
    for _ in 0..12 {
        flush();
        let mut made = None;
        let t = task(id);
        if sw::runner::JOBS.with(|j| j.borrow().iter().any(|(job, _, _)| job == "finish")) { let f = lock_of(Path::new(t.s("worktree"))); std::fs::write(&f, "").unwrap(); made = Some(f); }
        sw::runner::drain_jobs(&|job, jid, extra| { sw::jobs::run_job(job, jid, extra); flush(); });
        if let Some(f) = made { return f; }
        if t.at("link").b("pane") { sw::hook::on_pane(&sw::herdr::cli::current_socket(), t.at("link").s("pane")); }
    }
    panic!("the agent's turn never ended");
}

#[test]
fn main_is_not_half_merged_in_front_of_a_lock_that_stays_and_the_lock_is_named() {
    let w = world();
    let id = behind(&w);
    sw::clock::set(Some(sw::clock::now()));
    let lock = settle_locked(&id);
    let t = settle(&id);
    let tree = PathBuf::from(t.s("worktree"));
    assert_eq!(t.s("stage"), "failed", "{}", t.s("msg"));
    assert!(!merging(&tree), "a MERGE_HEAD was left behind");
    assert_eq!(git(&tree, &["log", "-1", "--format=%s"]), "v1", "the branch is where it was");
    let f = t.at("failure");
    assert!(f.s("title").contains("index is locked"), "{}", f.s("title"));
    for part in [lock.display().to_string().as_str(), "empty", "ago", "No running process"] { assert!(f.s("detail").contains(part), "{part}: {}", f.s("detail")); }
    assert!(f.s("next").contains(&lock.display().to_string()), "{}", f.s("next"));
    assert!(t.at("conflict").is_null(), "a lock is no conflict in the record of conflicts");
    assert!(lock.exists(), "the board never deletes a lock");
    // The human takes it away: the next finish merges main in.
    std::fs::remove_file(&lock).unwrap();
    finish_line::retry(&id).unwrap();
    let t = settle(&id);
    assert_eq!(t.s("stage"), "approval", "{}", t.at("failure"));
    assert!(tree.join("g.txt").exists());
}

#[test]
fn a_lock_that_goes_is_waited_out_before_main_is_merged() {
    let w = world();
    let id = behind(&w);
    sw::clock::set(Some(sw::clock::now()));
    let tree = PathBuf::from(task(&id).t("worktree"));
    let lock = lock_of(&tree);
    sw::clock::meanwhile(move || { let _ = std::fs::remove_file(&lock); });
    settle_locked(&id);
    let t = settle(&id);
    assert_eq!(t.s("stage"), "approval", "{}", t.at("failure"));
    assert!(tree.join("g.txt").exists(), "main is in");
}

#[test]
fn a_merge_into_your_checkout_in_front_of_a_lock_leaves_it_as_it_was() {
    let w = world();
    w.script(json!({ "worker": [{ "files": { "f.txt": "v1\n" }, "commit": "v1", "note": "Did v1." }] }));
    let id = w.add("Lands on a locked checkout");
    delegate(&id);
    assert_eq!(settle(&id).s("stage"), "approval");
    let head = git(&w.root, &["rev-parse", "HEAD"]);
    let lock = lock_of(&w.root);
    std::fs::write(&lock, "").unwrap();
    sw::clock::set(Some(sw::clock::now()));
    finish_line::approve(&id, None, false).unwrap();
    let t = settle(&id);
    assert_eq!(t.s("stage"), "approval");
    let f = t.at("failure");
    assert!(f.s("title").contains("index is locked"), "{}", f.s("title"));
    assert!(f.s("detail").contains(&lock.display().to_string()) && f.s("detail").contains("No running process"), "{}", f.s("detail"));
    assert!(!merging(&w.root) && lock.exists());
    assert_eq!(git(&w.root, &["rev-parse", "HEAD"]), head);
}

#[test]
fn a_lock_that_comes_during_the_merge_leaves_no_merge_half_done() {
    let w = world();
    sw::clock::set(Some(sw::clock::now()));
    git(&w.root, &["checkout", "-qb", "side"]); std::fs::write(w.root.join("s.txt"), "s\n").unwrap(); git(&w.root, &["add", "-A"]); git(&w.root, &["commit", "-qm", "side"]);
    git(&w.root, &["checkout", "-q", "-"]); std::fs::write(w.root.join("m.txt"), "m\n").unwrap(); git(&w.root, &["add", "-A"]); git(&w.root, &["commit", "-qm", "main"]);
    let (head, lock) = (git(&w.root, &["rev-parse", "HEAD"]), lock_of(&w.root));
    // What git 2.43 leaves in front of a lock, written by hand: a newer git (2.56) leaves no MERGE_HEAD there.
    let side = git(&w.root, &["rev-parse", "side"]);
    let half = || { std::fs::write(&lock, "").unwrap(); std::fs::write(w.root.join(".git/MERGE_HEAD"), format!("{side}\n")).unwrap(); assert!(merging(&w.root)); "error: Unable to write index.".to_string() };
    // One that stays: the merge is forgotten, the lock is said and left.
    let f = sw::git_lock::after_merge(&w.root, &head, half());
    assert!(f.restored && !merging(&w.root) && lock.exists());
    assert!(f.words().contains("Unable to write index") && f.words().contains(&lock.display().to_string()), "{}", f.words());
    std::fs::remove_file(&lock).unwrap();
    // One that goes: the merge is taken back the plain way.
    let said = half();
    { let lock = lock.clone(); sw::clock::meanwhile(move || { let _ = std::fs::remove_file(&lock); }); }
    let f = sw::git_lock::after_merge(&w.root, &head, said);
    assert!(f.restored && f.lock.is_none() && !merging(&w.root), "{}", f.words());
    assert_eq!(git(&w.root, &["status", "--porcelain"]), "");
}

#[test]
fn a_lock_a_running_process_holds_is_said_to_be_held() {
    let w = world();
    let lock = lock_of(&w.root);
    let open = std::fs::File::create(&lock).unwrap();
    let said = sw::git_lock::describe(&lock, &w.root);
    assert!(said.contains(&format!("(pid {})", std::process::id())) && !said.contains("No running process"), "{said}");
    drop(open);
    assert!(sw::git_lock::describe(&lock, &w.root).contains("No running process"));
}

#[test]
fn real_programs_a_command_that_does_not_heed_the_stop_is_ended_all_the_same() {
    let w = world();
    let began = w.base.join("deaf");
    let alive = || !began.exists();
    let start = Instant::now();
    let r = sw::runner::sh(&format!("trap '' TERM; touch '{}'; while :; do sleep 1; done", began.display()), &w.base, &[], 1.0, Some(&alive), None, None);
    assert!(r.aborted && start.elapsed() < Duration::from_secs(30), "{}", r.out);
}
