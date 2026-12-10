//! An agent that ended with its report while a helper's answer came back during its turn (HSW-218, 2026-10-15: the board
//! then held the task at "Finishing" through every turn after): its report finishes it. A helper is seen back by its own
//! saved conversation; and a task whose agent stopped with no report says so, needs you after `board.stuckAfter`, and
//! `finish` takes it to the check and the review. The cases of a report and a turn that goes on are in ready.rs.
mod no_progress;
mod ready;
mod ready_cancel;
mod silent;

use crate::common;
use common::*;
use serde_json::{json, Value};
use std::path::{Path, PathBuf};
use sw::json::*;

fn work(ends: &str) -> Value { json!({ "files": { "f.txt": "v1\n" }, "commit": "v1", "note": "Did v1.", "ends": ends, "hook": true }) }
fn reviewer_starts(w: &World) -> usize { calls(w).iter().filter(|c| regex::Regex::new(r"^agent start \S+-r ").unwrap().is_match(c)).count() }
fn write(file: &Path, lines: &[Value]) { std::fs::create_dir_all(file.parent().unwrap()).unwrap(); std::fs::write(file, lines.iter().map(|l| format!("{l}\n")).collect::<String>()).unwrap(); }
fn launched(at: &str, id: &str) -> Value { json!({ "timestamp": at, "type": "user", "message": { "role": "user", "content": [{ "type": "tool_result", "content": format!("Async agent launched successfully.\nagentId: {id} (internal ID)") }] } }) }

#[test]
fn a_helper_back_during_the_agents_turn_does_not_hold_its_finish() {
    let w = cut_world("30", json!({ "worker.agent": "claude" }));
    w.script(json!({ "worker": [work("claude-helper-back-mid-turn-made")] }));
    let id = w.add("Old installs");
    delegate(&id);
    let t = settle(&id);
    assert_eq!(t.s("stage"), "approval", "{} {}", t.s("msg"), t.at("failure"));
    assert_eq!(reviewer_starts(&w), 1);
    assert!(t.s("said").starts_with("Done. Old installs"), "{}", t.s("said"));
}

#[test]
fn a_helper_whose_own_conversation_ends_in_its_reply_is_back() {
    let _w = world();
    let started = sw::clock::now();
    let (launch, end) = (sw::clock::iso(started + 1000), sw::clock::iso(started + 5000));
    let file = PathBuf::from(std::env::var("CLAUDE_CONFIG_DIR").unwrap()).join("projects").join("x").join("s1.jsonl");
    let own = file.with_extension("").join("subagents").join("agent-aback01.jsonl");
    write(&file, &[launched(&launch, "aback01")]);
    assert_eq!(sw::agents::helpers::running("claude", &file, started), 1);
    // its own conversation, still at work: a tool call and no reply yet
    write(&own, &[json!({ "timestamp": launch, "type": "user", "message": { "role": "user", "content": "Map the old install." } }),
        json!({ "timestamp": launch, "type": "assistant", "message": { "role": "assistant", "content": [{ "type": "tool_use", "name": "Bash" }], "stop_reason": "tool_use" } })]);
    assert_eq!(sw::agents::helpers::running("claude", &file, started), 1);
    let reply = json!({ "timestamp": end, "type": "assistant", "message": { "role": "assistant", "content": [{ "type": "text", "text": "Mapped." }], "stop_reason": "end_turn" } });
    let mut lines = vec![json!({ "timestamp": launch, "type": "user", "message": { "role": "user", "content": "Map the old install." } }), reply.clone(), json!({ "type": "api-request", "timestamp": end })];
    write(&own, &lines);
    assert_eq!(sw::agents::helpers::running("claude", &file, started), 0);
    // sent on again after that reply (SendMessage): at work until a newer reply
    let later = sw::clock::iso(started + 9000);
    write(&file, &[launched(&launch, "aback01"), json!({ "timestamp": later, "type": "assistant", "message": { "role": "assistant", "content": [{ "type": "tool_use", "name": "SendMessage", "input": { "to": "aback01", "message": "Also the config." } }] } })]);
    assert_eq!(sw::agents::helpers::running("claude", &file, started), 1);
    lines.push(json!({ "timestamp": sw::clock::iso(started + 12000), "type": "assistant", "message": { "role": "assistant", "content": [{ "type": "text", "text": "And the config." }], "stop_reason": "end_turn" } }));
    write(&own, &lines);
    assert_eq!(sw::agents::helpers::running("claude", &file, started), 0);
}

/// An agent that stops with no report (one started before that rule): its turn's end, and the reply's after a tell,
/// start nothing. Its pane.
fn stuck(w: &World) -> (String, String) {
    let mut first = work("claude-helper-running-made"); first["ready"] = json!(false);
    w.script(json!({ "worker": [first, { "ends": "claude-finished-made", "hook": true, "ready": false }] }));
    let id = w.add("Stuck at finishing");
    delegate(&id);
    let t = settle(&id);
    assert_eq!(t.s("stage"), "working");
    sw::actions::talk::reply(&id, "Reply with your closing summary.", "you").unwrap();
    let pane = task(&id).at("link").t("pane");
    set_status(w, &pane, "working"); set_status(w, &pane, "idle"); // as herdr saw it: at work, then at rest
    (id, pane)
}

#[test]
fn finish_takes_a_task_stuck_at_finishing_to_the_check_and_the_review() {
    let w = cut_world("30", json!({ "worker.agent": "claude" }));
    let (id, pane) = stuck(&w);
    let t = settle(&id);
    // at work for the board, its stop handled with no report, herdr's count handled, the agent idle
    assert_eq!((t.s("stage"), t.b("turnOpen"), t.s("turnBy"), t.at("last").s("status")), ("working", false, "", "idle"), "{}", t.s("msg"));
    assert_eq!(t.at("last").at("comp"), t.at("handled").at("comp"));
    assert_eq!(row(&id).s("note"), "At rest, no report");
    assert_eq!(reviewer_starts(&w), 0);
    // While herdr sees its agent at work, finish is refused; at rest, it runs the finish line on what the agent said last.
    set_status(&w, &pane, "working");
    assert!(sw::actions::finish_line::finish_anyway(&id).unwrap_err().msg.contains("still at work"));
    set_status(&w, &pane, "idle");
    sw::actions::finish_line::finish_anyway(&id).unwrap();
    let t = settle(&id);
    assert_eq!(t.s("stage"), "approval", "{} {}", t.s("msg"), t.at("failure"));
    assert_eq!(reviewer_starts(&w), 1);
    assert!(!t.b("turnOpen") && !t.b("turnBy"));
    assert!(sw::actions::finish_line::finish_anyway(&id).unwrap_err().msg.contains("did not stop without a summary"));
}

#[test]
fn the_finish_key_is_offered_on_a_task_stuck_at_finishing_and_finishes_it() {
    let w = cut_world("30", json!({ "worker.agent": "claude" }));
    let (id, _) = stuck(&w);
    settle(&id);
    let mut s = common::board::open(&w.root, 34);
    s.s.sel = id.clone(); s.load();
    let text = s.screen(140).join("\n");
    assert!(text.contains("At rest, no report") && text.contains(&format!("{} finish with what its agent said last", sw::board::keys::key_name("yes"))), "{text}");
    s.press(&["ctrl+l"]);
    let t = settle(&id);
    assert_eq!(t.s("stage"), "approval", "{} {}", t.s("msg"), t.at("failure"));
    assert_eq!(reviewer_starts(&w), 1);
}

#[test]
fn a_task_at_finishing_past_board_stuck_after_needs_you_with_its_age_and_the_finish_key_still_finishes_it() {
    let w = cut_world("30", json!({ "worker.agent": "claude" }));
    let (id, _) = stuck(&w);
    settle(&id);
    assert_eq!((row(&id).s("state"), row(&id).s("note")), ("working", "At rest, no report"));
    sw::clock::advance(61 * 60_000);
    let r = row(&id);
    assert_eq!((r.s("state"), r.s("note")), ("blocked", "At rest, no report · stuck for 1h"));
    assert_eq!(sw::shown::states::group_of(&r), "needs you");
    let mut s = common::board::open(&w.root, 34);
    s.s.sel = id.clone(); s.load();
    let text = s.screen(140).join("\n");
    assert!(text.contains("At rest, no report · stuck for 1h") && text.contains(&format!("{} finish with what its agent said last", sw::board::keys::key_name("yes"))), "{text}");
    s.press(&["ctrl+l"]);
    let t = settle(&id);
    assert_eq!(t.s("stage"), "approval", "{} {}", t.s("msg"), t.at("failure"));
    assert_eq!(reviewer_starts(&w), 1);
}

#[test]
fn board_stuck_after_sets_when_finishing_counts_as_stuck_and_none_turns_it_off() {
    let w = cut_world("30", json!({ "worker.agent": "claude", "board.stuckAfter": "2h" }));
    let (id, _) = stuck(&w);
    settle(&id);
    sw::clock::advance(61 * 60_000);
    assert_eq!((row(&id).s("state"), row(&id).s("note")), ("working", "At rest, no report"));
    sw::clock::advance(60 * 60_000);
    assert_eq!(row(&id).s("note"), "At rest, no report · stuck for 2h");
    let set = ["set", "board.stuckAfter", "none"].map(String::from);
    sw::cli::tasks::command("set", &sw::cli::flags::parse(&set)).unwrap();
    sw::clock::advance(24 * 3_600_000);
    assert_eq!((row(&id).s("state"), row(&id).s("note")), ("working", "At rest, no report"));
}

#[test]
fn a_long_turn_just_ended_is_not_stuck_its_age_counts_from_when_it_came_to_rest() {
    let _w = world();
    let now = sw::clock::now();
    let (h, m) = (3_600_000, 60_000);
    let at_rest = |since: i64| obj(json!({ "id": "p/1", "stage": "working", "owner": "me", "app": "claude", "link": { "pane": "w1:p1" }, "armedAt": now - 3 * h, "workedAt": now - 2 * h, "handled": { "comp": 7 },
        "last": { "status": "idle", "comp": 7, "compAt": now - 3 * h, "at": now - m, "seqAt": since } }));
    let live = json!({ "status": "idle", "agent": { "completion_seq": 7 } });
    let s = sw::state::show(&at_rest(now - m), &live, now);
    assert_eq!((s.state, s.msg.as_str()), ("working", "At rest, no report"));
    let s = sw::state::show(&at_rest(now - 2 * h), &live, now);
    assert_eq!((s.state, s.msg.as_str(), s.stuck), ("blocked", "At rest, no report · stuck for 2h", true));
}
