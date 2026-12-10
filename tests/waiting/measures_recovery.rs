//! Property of the measures journal when writes fail during one or several solicitation transitions.
use super::measures::journal;
use crate::common::{self, *};
use common::pilot::ok;
use serde_json::json;
use std::fs;
use std::path::Path;
use sw::json::*;

/// Replace the sink with a directory while keeping its earlier lines. Restore it for the next successful write.
fn available(file: &Path, backup: &Path, can_write: bool) {
    match (file.is_dir(), can_write) {
        (true, true) => {
            fs::remove_dir(file).unwrap();
            if backup.exists() { fs::rename(backup, file).unwrap(); }
        }
        (false, false) => {
            if file.exists() { fs::rename(file, backup).unwrap(); }
            fs::create_dir(file).unwrap();
        }
        _ => {}
    }
}

#[test]
fn review_103_journal_recovers_each_episode_once_across_write_failure_schedules() {
    let w = world();
    sw::clock::set(Some(sw::clock::now()));
    let file = sw::store::measures::file();
    let backup = w.base.join("measures.backup");
    // Exhaustively fail every subset of the four steps. Also close by archive and delete the task while the sink is down.
    for close in ["working", "archive", "clear"] {
        for failed in 0..16 {
            let id = w.add("Journal recovery");
            let write = |step| available(&file, &backup, failed & (1 << step) == 0);
            let ask = |msg| { ok(&["report", &id, "--state", "blocked", "--motif", "outil-en-panne", "--question", msg, "--suggest", "Yes, continue.", "--pourquoi", "The work is ready for a decision."]); };
            write(0);
            ask("First question?");
            sw::clock::advance(2_000);
            write(1);
            ask("Repeated report?");
            write(2);
            ok(&["report", &id, "--state", "working"]);
            ask("Second question?");
            sw::clock::advance(5_000);
            write(3);
            if close == "working" { ok(&["report", &id, "--state", close]); } else { ok(&[close, &id]); }
            available(&file, &backup, true);
            sw::keeper::tick_once(&w.socket, false);
            sw::keeper::tick_once(&w.socket, false);
            let events = journal(&id);
            let actual: Vec<_> = events.iter().map(|e| (e.s("event"), e.s("question"), e.i("wait_seconds"))).collect();
            assert_eq!(actual, [("asked", "First question?", 0), ("answered", "First question?", 2),
                ("asked", "Second question?", 0), ("answered", "Second question?", 5)], "close={close}, failure mask={failed:04b}");
        }
    }
}

#[test]
fn review_103_keeper_replays_a_pending_row_without_a_task_change_or_duplicate() {
    let w = world();
    let id = w.add("Journal recovery");
    let file = sw::store::measures::file();
    let backup = w.base.join("measures.backup");
    available(&file, &backup, false);
    ok(&["report", &id, "--state", "blocked", "--motif", "outil-en-panne", "--msg", "Restore the integration", "--question", "May I continue?", "--suggest", "Yes, continue.", "--pourquoi", "The work is ready for a decision."]);
    assert!(journal(&id).is_empty());
    available(&file, &backup, true);
    let pass = || { sw::keeper::tick_once(&w.socket, false); };
    pass();
    let asked = journal(&id);
    assert_eq!(asked.len(), 1, "{asked:?}");
    // Simulate stopping after a complete append and before its acknowledgement, followed by a partial last line.
    let mut t = task(&id);
    t.put("pendingRequestMeasures", json!(asked));
    sw::store::tasks::save(&t).unwrap();
    use std::io::Write;
    write!(fs::OpenOptions::new().append(true).open(&file).unwrap(), "{{\"event\":\"asked\",").unwrap();
    pass();
    pass();
    assert_eq!(journal(&id), asked);
    assert!(!task(&id).has("pendingRequestMeasures"));
}
