//! A report that no longer stands, and one that comes late: a turn typed in the agent's terminal after its stop (seen
//! by herdr, or not), a turn the board starts in the same millisecond, a `ready` that comes once its stop was handled,
//! and Codex, whose status herdr cannot read: a stop with no report says so there too.
use super::ready::{at_rest, conversation, merged, merging_world, report, reviewer_starts};
use crate::common;
use common::*;
use serde_json::json;
use std::path::PathBuf;
use sw::json::*;

#[test]
fn a_turn_typed_in_its_terminal_after_its_stop_cancels_the_ready_it_gave_before() {
    let w = merging_world();
    w.script(json!({ "worker": [{ "files": { "f.txt": "v1\n" }, "commit": "v1", "ready": true, "status": "working" }] }));
    let id = w.add("Told more in its terminal");
    delegate(&id);
    let t = settle(&id);
    let p = t.at("link").t("pane");
    at_rest(&w, &p); // its stop, with its `ready`; the finish line not run yet
    // you type in its terminal: it works on v2, and stops with no new report
    let tree = PathBuf::from(t.s("worktree"));
    std::fs::write(tree.join("f.txt"), "v2\n").unwrap(); common::worktrees::git(&tree, &["commit", "-qam", "v2"]).unwrap();
    set_status(&w, &p, "working");
    assert!(!sw::flow::ready::pending(&task(&id)), "a turn after its stop: the report no longer stands");
    at_rest(&w, &p);
    let t = settle(&id);
    assert_eq!((t.s("stage"), merged(&w), reviewer_starts(&w)), ("working", String::new(), 0), "{} {}", t.s("msg"), t.at("failure"));
    assert_eq!(row(&id).s("note"), sw::state::NO_REPORT);
}

#[test]
fn a_turn_the_board_starts_in_the_same_millisecond_as_the_ready_cancels_it() {
    let w = world();
    w.script(json!({ "worker": [{ "status": "working" }, { "status": "working" }] }));
    let id = w.add("Same moment");
    delegate(&id);
    settle(&id);
    sw::clock::set(Some(sw::clock::now()));
    report(&id, "ready", "Done.");
    sw::actions::talk::tell(&id, "Also the README.", false).unwrap();
    assert_eq!(task(&id).i("armedAt"), sw::clock::now());
    assert!(!sw::flow::ready::pending(&task(&id)));
    let p = task(&id).at("link").t("pane");
    at_rest(&w, &p);
    let t = settle(&id);
    sw::clock::set(None);
    assert_eq!((t.s("stage"), reviewer_starts(&w)), ("working", 0), "{} {}", t.s("msg"), t.at("failure"));
}

#[test]
fn a_ready_that_comes_once_its_stop_was_handled_is_taken() {
    let w = merging_world();
    w.script(json!({ "worker": [{ "files": { "f.txt": "v1\n" }, "commit": "v1", "ready": false }] }));
    let id = w.add("Reports late");
    delegate(&id);
    assert_eq!(settle(&id).s("stage"), "working");
    report(&id, "ready", "Did v1.");
    let t = settle(&id);
    assert_eq!((t.s("stage"), merged(&w)), ("done", "v1".to_string()), "{} {}", t.s("msg"), t.at("failure"));
}

#[test]
fn a_turn_typed_after_a_stop_herdr_was_never_seen_at_rest_for_still_cancels_the_ready() {
    let w = merging_world();
    w.script(json!({ "worker": [{ "files": { "f.txt": "v1\n" }, "commit": "v1", "ready": true, "status": "working", "ends": "claude-finished-made" }] }));
    let id = w.add("Its rest unseen");
    delegate(&id);
    let t = settle(&id);
    let p = t.at("link").t("pane");
    // it stops: herdr counts the turn finished, and that reading never reaches the board
    w.patch(|s| { let seq = s.i("seq") + 1; s["seq"] = json!(seq); for x in s["panes"].as_array_mut().unwrap() { if x.s("pane_id") == p { x["agent"]["status"] = json!("done"); x["agent"]["seq"] = json!(seq); x["agent"]["completion"] = json!(seq); } } });
    // you type in its terminal: it works on v2 (herdr says nothing of finished turns meanwhile), and stops with no report
    set_status(&w, &p, "working");
    let file = conversation();
    { use std::io::Write; let at = sw::clock::iso(sw::clock::now() + 60_000); let _ = std::fs::OpenOptions::new().append(true).open(&file).and_then(|mut f| writeln!(f, "{}", json!({ "type": "user", "uuid": "u-typed", "timestamp": at, "message": { "role": "user", "content": "Make it v2." } }))); }
    let tree = PathBuf::from(t.s("worktree"));
    std::fs::write(tree.join("f.txt"), "v2\n").unwrap(); common::worktrees::git(&tree, &["commit", "-qam", "v2"]).unwrap();
    at_rest(&w, &p);
    let t = settle(&id);
    assert_eq!((t.s("stage"), merged(&w), reviewer_starts(&w)), ("working", String::new(), 0), "{} {}", t.s("msg"), t.at("failure"));
    assert!(!sw::flow::ready::pending(&t));
}

#[test]
fn nor_when_nothing_of_that_turn_is_in_its_conversation() {
    let w = merging_world();
    w.script(json!({ "worker": [{ "files": { "f.txt": "v1\n" }, "commit": "v1", "ready": true, "status": "working" }] }));
    let id = w.add("Its rest unseen");
    delegate(&id);
    let t = settle(&id);
    let p = t.at("link").t("pane");
    // the same, seen through herdr alone: its rest's reading never comes, the next one is at work in a later state
    w.patch(|s| { let seq = s.i("seq") + 1; s["seq"] = json!(seq); for x in s["panes"].as_array_mut().unwrap() { if x.s("pane_id") == p { x["agent"]["status"] = json!("done"); x["agent"]["seq"] = json!(seq); x["agent"]["completion"] = json!(seq); } } });
    // you type in its terminal: it works on v2 (herdr says nothing of finished turns meanwhile), and stops with no report
    set_status(&w, &p, "working");
    let tree = PathBuf::from(t.s("worktree"));
    std::fs::write(tree.join("f.txt"), "v2\n").unwrap(); common::worktrees::git(&tree, &["commit", "-qam", "v2"]).unwrap();
    at_rest(&w, &p);
    let t = settle(&id);
    assert_eq!((t.s("stage"), merged(&w), reviewer_starts(&w)), ("working", String::new(), 0), "{} {}", t.s("msg"), t.at("failure"));
    assert!(!sw::flow::ready::pending(&t));
}

#[test]
fn a_repair_the_board_sends_in_the_same_millisecond_as_the_ready_cancels_it() {
    let w = world();
    w.script(json!({ "worker": [{ "status": "working" }, { "status": "working" }] }));
    let id = w.add("Check failed");
    delegate(&id);
    settle(&id);
    sw::clock::set(Some(sw::clock::now()));
    report(&id, "ready", "Done.");
    assert_eq!(sw::flow::send::send_own(&id, "The check failed: fix it.", "check", false, Obj::new(), 0).unwrap(), "sent");
    let t = task(&id);
    sw::clock::set(None);
    assert!(!sw::flow::ready::pending(&t), "{}", t.at("ready"));
}

#[test]
fn a_codex_ready_that_comes_once_its_notify_hook_reported_the_stop_is_taken() {
    let w = cut_world("30", json!({ "worker.agent": "codex", "merge.by": "itself", "merge.pr": false }));
    w.script(json!({ "worker": [{ "files": { "f.txt": "v1\n" }, "commit": "v1", "ends": "codex-finished-made", "hook": true, "ready": false, "status": "unknown" }] }));
    let id = w.add("Codex reports late");
    delegate(&id);
    assert_eq!(settle(&id).s("stage"), "working");
    sw::store::tasks::patch(&id, |t| { t.put("hooked", true); }).unwrap(); // as with its notify hook on: it reported that stop
    assert!(task(&id).b("restAt"));
    report(&id, "ready", "Did v1.");
    let t = settle(&id);
    assert_eq!((t.s("stage"), merged(&w)), ("done", "v1".to_string()), "{} {}", t.s("msg"), t.at("failure"));
}

#[test]
fn a_codex_stop_with_no_report_says_so_and_is_stuck_after_board_stuck_after() {
    let w = cut_world("30", json!({ "worker.agent": "codex" }));
    w.script(json!({ "worker": [{ "files": { "f.txt": "v1\n" }, "commit": "v1", "ends": "codex-finished-made", "hook": true, "ready": false, "status": "unknown" }] }));
    let id = w.add("Codex forgets to report");
    delegate(&id);
    let t = settle(&id);
    assert_eq!((t.s("stage"), reviewer_starts(&w)), ("working", 0), "{} {}", t.s("msg"), t.at("failure"));
    assert_eq!((row(&id).s("state"), row(&id).s("note")), ("working", sw::state::NO_REPORT));
    sw::clock::set(Some(sw::clock::now() + 61 * 60_000));
    let r = row(&id);
    assert_eq!((r.s("state"), r.s("note"), r.b("finishingStuck")), ("blocked", "At rest, no report · stuck for 1h", true));
    sw::clock::set(None);
}

/// A line appended to a saved conversation.
fn append(file: &std::path::Path, v: serde_json::Value) { use std::io::Write; let _ = std::fs::OpenOptions::new().append(true).open(file).and_then(|mut f| writeln!(f, "{v}")); }

#[test]
fn a_whole_turn_typed_after_the_ready_unseen_by_herdr_its_prompt_far_back_still_cancels_it() {
    let w = merging_world();
    w.script(json!({ "worker": [{ "files": { "f.txt": "v1\n" }, "commit": "v1", "ready": true, "status": "working", "ends": "claude-finished-made" }] }));
    let id = w.add("A long turn unseen");
    delegate(&id);
    let t = settle(&id);
    // its stop and your next turn in its terminal, none of it seen by herdr's readings: a prompt, then 1 MiB of output
    let (file, at) = (conversation(), sw::clock::now() + 60_000);
    append(&file, json!({ "type": "user", "uuid": "u-typed", "timestamp": sw::clock::iso(at), "message": { "role": "user", "content": "Make it v2." } }));
    append(&file, json!({ "type": "assistant", "uuid": "a-tool", "timestamp": sw::clock::iso(at + 1), "message": { "id": "msg_tool", "role": "assistant", "stop_reason": "tool_use", "content": [{ "type": "tool_use", "id": "toolu_1", "name": "Bash", "input": {} }] } }));
    append(&file, json!({ "type": "user", "uuid": "u-out", "timestamp": sw::clock::iso(at + 2), "message": { "role": "user", "content": [{ "type": "tool_result", "tool_use_id": "toolu_1", "content": "x".repeat(1 << 20) }] } }));
    append(&file, json!({ "type": "assistant", "uuid": "a-end", "timestamp": sw::clock::iso(at + 3), "message": { "id": "msg_v2", "role": "assistant", "stop_reason": "end_turn", "content": [{ "type": "text", "text": "Made it v2." }] } }));
    let tree = PathBuf::from(t.s("worktree"));
    std::fs::write(tree.join("f.txt"), "v2\n").unwrap(); common::worktrees::git(&tree, &["commit", "-qam", "v2"]).unwrap();
    at_rest(&w, t.at("link").s("pane")); // the one reading the board gets: its final rest
    let t = settle(&id);
    assert_eq!((t.s("stage"), merged(&w), reviewer_starts(&w)), ("working", String::new(), 0), "{} {}", t.s("msg"), t.at("failure"));
    assert!(!sw::flow::ready::pending(&t));
}

#[test]
fn nor_when_its_last_line_alone_is_longer_than_the_end_read() {
    let w = merging_world();
    w.script(json!({ "worker": [{ "files": { "f.txt": "v1\n" }, "commit": "v1", "ready": true, "status": "working", "ends": "claude-finished-made" }] }));
    let id = w.add("A long turn unseen");
    delegate(&id);
    let t = settle(&id);
    // its stop and your next turn in its terminal, none of it seen by herdr's readings: a prompt, then 1 MiB of output, its last line: no whole line in the end read
    let (file, at) = (conversation(), sw::clock::now() + 60_000);
    append(&file, json!({ "type": "user", "uuid": "u-typed", "timestamp": sw::clock::iso(at), "message": { "role": "user", "content": "Make it v2." } }));
    append(&file, json!({ "type": "assistant", "uuid": "a-tool", "timestamp": sw::clock::iso(at + 1), "message": { "id": "msg_tool", "role": "assistant", "stop_reason": "tool_use", "content": [{ "type": "tool_use", "id": "toolu_1", "name": "Bash", "input": {} }] } }));
    append(&file, json!({ "type": "user", "uuid": "u-out", "timestamp": sw::clock::iso(at + 2), "message": { "role": "user", "content": [{ "type": "tool_result", "tool_use_id": "toolu_1", "content": "x".repeat(1 << 20) }] } }));
    let tree = PathBuf::from(t.s("worktree"));
    std::fs::write(tree.join("f.txt"), "v2\n").unwrap(); common::worktrees::git(&tree, &["commit", "-qam", "v2"]).unwrap();
    at_rest(&w, t.at("link").s("pane")); // the one reading the board gets: its final rest
    let t = settle(&id);
    assert_eq!((t.s("stage"), merged(&w), reviewer_starts(&w)), ("working", String::new(), 0), "{} {}", t.s("msg"), t.at("failure"));
    assert!(!sw::flow::ready::pending(&t));
}

#[test]
fn a_codex_ready_in_a_new_turn_is_not_taken_on_the_stop_its_hook_reported_for_the_turn_before() {
    let w = cut_world("30", json!({ "worker.agent": "codex", "merge.by": "itself", "merge.pr": false }));
    w.script(json!({ "worker": [{ "files": { "f.txt": "v1\n" }, "commit": "v1", "ends": "codex-finished-made", "hook": true, "ready": false, "status": "unknown" }] }));
    let id = w.add("Codex goes on");
    delegate(&id);
    let t = settle(&id);
    assert_eq!(t.s("stage"), "working");
    sw::store::tasks::patch(&id, |t| { t.put("hooked", true); }).unwrap(); // its notify hook on: it reported that stop
    // a new turn typed in its terminal: it starts, commits v2 and reports, and has not stopped yet
    let sessions = PathBuf::from(std::env::var("CODEX_HOME").unwrap()).join("sessions").join("2026");
    let file = sw::agents::read_turn::find_file(&sessions, &|n| n.ends_with(".jsonl"), 1).into_iter().next().expect("its conversation");
    let rest = task(&id).i("restAt");
    let at = sw::clock::iso(rest + 1000);
    append(&file, json!({ "timestamp": at, "type": "event_msg", "payload": { "type": "task_started" } }));
    append(&file, json!({ "timestamp": at, "type": "response_item", "payload": { "type": "message", "role": "user", "content": [{ "type": "input_text", "text": "Make it v2." }] } }));
    let tree = PathBuf::from(t.s("worktree"));
    std::fs::write(tree.join("f.txt"), "v2\n").unwrap(); common::worktrees::git(&tree, &["commit", "-qam", "v2"]).unwrap();
    sw::clock::set(Some(rest + 5000)); report(&id, "ready", "Made it v2."); sw::clock::set(None); // a while into that turn
    let t = settle(&id);
    assert_eq!((t.s("stage"), merged(&w), reviewer_starts(&w)), ("working", String::new(), 0), "{} {}", t.s("msg"), t.at("failure"));
    assert!(sw::flow::ready::pending(&t), "its report stands, for that turn's own stop");
}
