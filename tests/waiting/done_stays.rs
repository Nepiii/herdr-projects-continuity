//! A done task stays done: whatever its agent, the board or a runner asks, and in whatever order it comes; only a
//! message or a delegation starts it again. What is refused is noted in the task's log.
use crate::common;
use common::pilot::{cli, in_pane, ok};
use common::*;
use serde_json::{json, Value};
use std::path::PathBuf;
use sw::actions::filing::{report, Report};
use sw::json::*;
use sw::store::tasks::{patch, update, Change};

fn at_work(w: &World) -> (String, PathBuf) {
    in_pane(w, "");
    sw::store::repos::repo_of(&w.root).unwrap(); // the board knows the repo
    ok(&["set", "repo.documents", "docs", "--repo", "proj"]);
    ok(&["set", "merge.by", "itself"]);
    ok(&["set", "review.when", "never"]);
    ok(&["set", "workspace.cleanup", "false"]); // its clean-up stops what runs in the worktree: the git that is held
    w.script(json!({ "worker": [{ "status": "working" }] }));
    let id = w.add("Write it");
    delegate(&id);
    let t = settle(&id);
    assert_eq!(t.s("stage"), "working", "{}", t.at("failure"));
    let tree = PathBuf::from(t.s("worktree"));
    std::fs::write(tree.join("choice.txt"), "work\n").unwrap();
    git(&tree, &["add", "-A"]); git(&tree, &["commit", "-qm", "Work"]);
    (id, tree)
}
fn agents(state: &str) -> Report { Report { state: state.into(), motif: (state == "blocked").then(|| "regle-metier".into()), msg: "Done.".into(), own: "agent", ..Default::default() } }
fn journal(id: &str) -> Vec<String> { read(&sw::store::files::dir_of(id).join("runner.log")).lines().filter(|l| l.contains(" refused: ")).map(String::from).collect() }
fn until(done: impl Fn() -> bool) -> bool { for _ in 0..2000 { if done() { return true; } std::thread::sleep(std::time::Duration::from_millis(10)); } false }

/// The reviewer's check of PRJ-25: git's answer on rapport.md is held until the work has merged.
#[test]
fn real_programs_a_ready_refused_for_a_document_once_the_work_has_merged_leaves_the_task_done() {
    let w = world();
    let (id, tree) = at_work(&w);
    report(&id, agents("ready")).unwrap();
    std::fs::write(tree.join("rapport.md"), "A report\n").unwrap();
    let bin = w.base.join("held-bin");
    std::fs::create_dir_all(&bin).unwrap();
    let path = std::env::var("PATH").unwrap();
    let real = std::env::split_paths(&path).map(|d| d.join("git")).find(|p| p.exists()).unwrap();
    let (held, go) = (w.base.join("held"), w.base.join("go"));
    std::fs::write(bin.join("git"), format!("#!/bin/sh\nif [ \"$1\" = ls-tree ] && [ ! -e '{h}' ]; then '{g}' \"$@\" > '{h}.out'; cd /; : > '{h}'; n=0; while [ ! -e '{o}' ] && [ $n -lt 1000 ]; do sleep 0.02; n=$((n+1)); done; cat '{h}.out'; exit 0; fi\nexec '{g}' \"$@\"\n", g = real.display(), h = held.display(), o = go.display())).unwrap();
    use std::os::unix::fs::PermissionsExt;
    std::fs::set_permissions(bin.join("git"), std::fs::Permissions::from_mode(0o755)).unwrap();
    unsafe { std::env::set_var("PATH", format!("{}:{path}", bin.display())) };
    let late = { let id = id.clone(); std::thread::spawn(move || report(&id, agents("ready")).map(|_| ()).map_err(|e| e.msg)) };
    let was_held = until(|| held.exists());
    std::fs::remove_file(tree.join("rapport.md")).unwrap();
    let p = task(&id).at("link").t("pane");
    set_status(&w, &p, "idle");
    sw::jobs::run_job("finish", &id, &[]);
    let before = settle(&id);
    let waits = !late.is_finished();
    std::fs::write(&go, "").unwrap();
    let said = late.join().unwrap();
    unsafe { std::env::set_var("PATH", path) };
    assert!(was_held && waits, "git's answer was held until after the merge");
    assert_eq!(before.s("stage"), "done", "{} {}", before.s("msg"), before.at("failure"));
    assert!(git(&w.root, &["ls-tree", "--name-only", "main"]).contains("choice.txt"), "merged");
    assert_eq!((task(&id).s("stage"), task(&id).i("reportSeq")), ("done", before.i("reportSeq")));
    assert!(said.is_err_and(|e| e.contains("stays done")), "the late ready is refused");
    let j = journal(&id);
    assert_eq!(j.len(), 1, "{j:?}");
    assert!(j[0].contains(&format!("{id} is done and stays done, it does not become working")) && j[0].contains("filing.rs"), "{j:?}");
    println!("journal: {}", j[0]);
}

/// A step of a sequence: what the agent, the human, the board or a runner does, or the second half of something begun
/// before (its check passed, its write comes now).
fn step(id: &str, n: u64) {
    match n {
        0 => { let _ = report(id, agents("ready")); }
        1 => { let _ = report(id, agents("blocked")); }
        2 => { let _ = update(id, |t| { sw::actions::choices::withdraw(t); Ok(Change::Write) }); } // a refused ready, released
        3 => { let _ = update(id, |t| { t.put("stage", "working"); sw::flow::ready::next_report(t); Ok(Change::Write) }); } // a taken ready, released
        4 => { for s in ["idle", "error"] { let _ = report(id, Report { state: s.into(), ..Default::default() }); } }
        5 => { let _ = sw::actions::talk::stop(id); }
        6 => { let mut g = sw::runner::Guard::free(id); let _ = g.set(|t| { t.put("stage", "approval"); }); } // a runner's write
        7 => { let _ = sw::flow::send::send_own(id, "Fix it.", "review", false, Obj::new(), 0); }
        8 => { let _ = sw::actions::talk::tell(id, "Carry on.", false); } // the board's own words
        9 => { let _ = cli(&["report", id, "--choix", "--question", "q", "--option", "o", "--pourquoi", "p", "--preuve", "e", "--commit", "HEAD"]); }
        10 => { let t = task(id); if t.s("stage") != "done" { patch(id, |t| { t.put("stage", "merging"); }).unwrap(); } }
        _ => { let _ = patch(id, |t| { t.put("stage", "done"); t.put("runner", Value::Null); }); } // the merge
    }
}
#[test]
fn no_order_of_ready_refusal_and_merge_takes_a_task_out_of_done() {
    let w = world();
    let (id, _) = at_work(&w);
    let clean = task(&id);
    let mut x: u64 = 43;
    let mut rand = |n: u64| { x ^= x << 13; x ^= x >> 7; x ^= x << 17; x % n };
    let (mut merged, mut refused) = (0, 0);
    for run in 0..60 {
        sw::store::tasks::reopen(&id, |t| { *t = clean.clone(); Ok(Change::Write) }).unwrap();
        let merge_at = rand(8) as usize;
        let mut trail = vec![];
        for i in 0..16 {
            let n = if i == merge_at { 11 } else { rand(12) };
            let was = task(&id);
            let log = journal(&id).len();
            trail.push(n);
            step(&id, n);
            let t = task(&id);
            if was.s("stage") == "done" {
                assert_eq!((t.s("stage"), t.i("reportSeq")), ("done", was.i("reportSeq")), "run {run}: {trail:?}");
                refused += journal(&id).len() - log;
                // Each write that asked for another stage is refused and noted.
                if [2, 3, 6, 7].contains(&n) { assert!(journal(&id).len() > log, "run {run}: {trail:?}"); }
            } else if t.s("stage") == "done" { merged += 1; }
        }
    }
    assert!(merged >= 60 && refused > 100, "{merged} merges, {refused} refusals");
}

#[test]
fn a_done_task_is_refused_every_other_stage_whoever_asks_and_only_a_message_or_a_delegation_starts_it_again() {
    let w = world();
    let (id, _) = at_work(&w);
    let stages = sw::store::files::STAGES;
    patch(&id, |t| { t.put("stage", "done"); }).unwrap();
    for s in stages.iter().filter(|s| **s != "done") {
        let before = task(&id);
        let e = patch(&id, |t| { t.put("stage", *s); t.put("msg", "lost"); }).unwrap_err();
        assert!(e.msg.contains("stays done"), "{}", e.msg);
        assert_eq!(task(&id), before, "{s}: nothing of a refused change is written");
    }
    assert_eq!(journal(&id).len(), stages.len() - 1);
    // What keeps it done is written, and not noted.
    patch(&id, |t| { t.put("msg", "Merged"); }).unwrap();
    assert_eq!((task(&id).s("msg"), journal(&id).len()), ("Merged", stages.len() - 1));
    assert!(sw::actions::talk::tell(&id, "the board's own words", false).is_err());
    assert!(sw::store::inbox::pending_text(&id).is_empty(), "nothing waits for its next turn");
    assert_eq!(task(&id).s("stage"), "done");
    sw::actions::talk::reply(&id, "one more thing", "coordinator").unwrap();
    assert_eq!(task(&id).s("stage"), "working");
    let notes = journal(&id).len();
    patch(&id, |t| { t.put("stage", "done"); }).unwrap();
    patch(&id, |t| { t.put("runner", Value::Null); t.put("autoMerge", false); }).unwrap();
    delegate(&id);
    assert!(task(&id).s("stage") != "done" && journal(&id).len() == notes);
}

#[test]
fn opening_a_done_tasks_terminal_starts_its_agent_again_and_leaves_it_done() {
    let w = cut_world("30", json!({}));
    w.script(json!({ "worker": [{ "ends": "claude-usage-limit-made" }] }));
    let id = w.add("Look");
    delegate(&id);
    settle(&id);
    patch(&id, |t| { t.put("stage", "done"); t.put("said", "Looked."); t.put("sent", Value::Null); }).unwrap();
    assert!(sw::delegate::launch::resumable(&task(&id)), "its conversation is there");
    w.patch(|s| { for p in s["panes"].as_array_mut().unwrap() { p["agent"] = Value::Null; } });
    let (_, has, t) = sw::delegate::jobs::reopen(&id, true).unwrap();
    assert!(has, "its agent runs again");
    assert_eq!((t.s("stage"), journal(&id).len()), ("done", 0));
}

/// `asked` is under way in a thread of its own, its look at the task done, and waits for the task's lock, held here until
/// `moved` was written.
fn overtaken<T: Send + 'static>(id: &str, asked: impl FnOnce() -> T + Send + 'static, moved: impl FnOnce(&mut Obj)) -> T {
    let mut late = None;
    sw::store::files::with_task_lock(id, 2000, || {
        late = Some(std::thread::spawn(asked));
        std::thread::sleep(std::time::Duration::from_millis(700));
        let mut t = task(id);
        moved(&mut t);
        sw::store::tasks::save(&t)
    }).unwrap();
    late.unwrap().join().unwrap()
}
#[test]
fn real_programs_a_retry_overtaken_by_done_does_not_start_the_task_again() {
    let w = world();
    for (stage, agent) in [("start", false), ("attempts", true)] {
        let id = w.add("Never started");
        patch(&id, |t| { t.put("stage", "failed"); t.put("failure", json!({ "stage": stage, "title": "Could not start", "detail": "x" })); if agent { t.put("attempts", json!([])); } }).unwrap();
        let r = { let id = id.clone(); overtaken(&id.clone(), move || sw::actions::finish_line::retry(&id).map(|s| s.msg).map_err(|e| e.msg), |t| { t.put("stage", "done"); }) };
        assert_eq!((task(&id).s("stage"), journal(&id).len()), ("done", 1), "{r:?}");
        assert!(r.unwrap_err().contains("stays done"));
    }
}
#[test]
fn real_programs_an_old_review_sent_back_as_the_task_is_delegated_again_changes_nothing_of_the_new_round() {
    let w = world();
    let id = w.add("Reviewed");
    patch(&id, |t| { t.put("stage", "done"); t.put("review", json!({ "text": "Fix it", "score": 2 })); }).unwrap();
    assert!(sw::gate::sendable(task(&id).at("review")));
    let r = { let id = id.clone(); overtaken(&id.clone(), move || sw::actions::finish_line::send_review(&id).map(|s| s.msg).map_err(|e| e.msg), |t| { t.put("stage", "after"); }) };
    let t = task(&id);
    assert_eq!((t.s("stage"), t.i("reviewRounds"), sw::store::inbox::pending_text(&id).len()), ("after", 0, 0), "{r:?}");
    assert!(r.is_err());
}
#[test]
fn what_a_done_tasks_agent_or_you_ask_of_it_is_noted_also_when_it_is_refused_on_sight() {
    let w = world();
    let (id, _) = at_work(&w);
    patch(&id, |t| { t.put("stage", "done"); }).unwrap();
    let mut lines = 0;
    for state in ["ready", "blocked", "dropped"] {
        let seq = task(&id).i("reportSeq");
        assert!(report(&id, agents(state)).is_err());
        lines += 1;
        assert_eq!((task(&id).i("reportSeq"), journal(&id).len()), (seq, lines), "{state}: {:?}", journal(&id));
    }
    // Dropped is final, and noted too.
    patch(&id, |t| { t.put("dropped", json!({ "at": 1, "msg": "no request" })); }).unwrap();
    for state in ["ready", "blocked"] { assert!(report(&id, agents(state)).is_err_and(|e| e.msg.contains("was dropped"))); lines += 1; assert_eq!(journal(&id).len(), lines, "{state}"); }
    // A stop of one with no agent left, refused inside its change.
    patch(&id, |t| { t.put("link", json!({})); }).unwrap();
    assert!(sw::actions::talk::stop(&id).is_err());
    assert_eq!(journal(&id).len(), lines + 1, "{:?}", journal(&id));
}
#[test]
fn real_programs_your_message_overtaken_by_done_starts_the_task_again_and_waits_for_its_agent_once() {
    let w = world();
    let id = w.add("Not started");
    let r = { let id = id.clone(); overtaken(&id.clone(), move || sw::actions::talk::reply(&id, "go on", "you").map(|s| s.msg).map_err(|e| e.msg), |t| { t.put("stage", "done"); }) };
    assert!(r.is_ok(), "{r:?}");
    assert!(["queued", "starting"].contains(&task(&id).s("stage")), "{}", task(&id).s("stage"));
    assert_eq!((sw::store::inbox::pending_text(&id).len(), journal(&id).len()), (1, 0));
}
