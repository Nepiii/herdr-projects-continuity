//! The end of a task's work comes from its agent's own report (`report --state ready`), never from a stop the board
//! deduces: a turn its program makes go on (a Stop hook that blocks, an injected notice) is merged as it ends, a newer
//! report replaces an older one even in a finish line under way, a report that comes before its answer is written
//! finishes all the same, and a stop with no report starts nothing. The cases PRJ-7's review found (F1, F2, F3, F5).
use crate::common;
use common::*;
use serde_json::json;
use std::path::{Path, PathBuf};
use sw::json::*;

pub(super) fn reviewer_starts(w: &World) -> usize { calls(w).iter().filter(|c| regex::Regex::new(r"^agent start \S+-r ").unwrap().is_match(c)).count() }
pub(super) fn merged(w: &World) -> String { worktrees_git(&w.root, &["show", "main:f.txt"]) }
fn worktrees_git(dir: &Path, a: &[&str]) -> String { common::worktrees::git(dir, a).unwrap_or_default() }
pub(super) fn merging_world() -> World { cut_world("30", json!({ "worker.agent": "claude", "merge.by": "itself", "merge.pr": false })) }
/// herdr sees the agent at rest after a finished turn (its count of finished turns moves on).
pub(super) fn at_rest(w: &World, pane: &str) { w.patch(|s| { let seq = s.i("seq") + 1; s["seq"] = json!(seq); for x in s["panes"].as_array_mut().unwrap() { if x.s("pane_id") == pane { x["agent"]["status"] = json!("done"); x["agent"]["seq"] = json!(seq); x["agent"]["completion"] = json!(seq); } } }); on_pane(w, pane); }
pub(super) fn report(id: &str, state: &str, msg: &str) { sw::actions::filing::report(id, sw::actions::filing::Report { state: state.into(), motif: (state == "blocked").then(|| "regle-metier".into()), msg: msg.into(), own: "agent", ..Default::default() }).unwrap(); }
/// Its first stop, reported (`ready` first) while herdr still sees it at work; `then` is the rest of the same turn.
fn goes_on(w: &World, ending: &str, first: [usize; 2], rest: [usize; 2], again: bool) -> String {
    w.script(json!({ "worker": [{ "files": { "f.txt": "v1\n" }, "commit": "v1", "note": "Did v1.", "ready": true, "readyMsg": "Did v1.", "ends": ending, "lines": first, "hook": true, "status": "working", "after": 0,
        "then": { "files": { "f.txt": "v2\n" }, "commit": "v2", "note": "Did v2.", "ready": again, "readyMsg": "Did v2.", "ends": ending, "lines": rest, "hook": true } }] }));
    let id = w.add("Goes on by itself");
    delegate(&id);
    let t = settle(&id);
    // F1, F3: the first stop is not taken while herdr sees the agent at work: nothing is checked, reviewed or merged.
    assert_eq!((t.s("stage"), reviewer_starts(w), merged(w)), ("working", 0, String::new()), "{} {}", t.s("msg"), t.at("failure"));
    w.go_on(&t);
    settle(&id);
    id
}

#[test]
fn f1_a_stop_hook_that_blocks_the_stop_the_turn_it_starts_is_the_one_merged() {
    let w = merging_world();
    let id = goes_on(&w, "claude-stop-hook-blocked", [0, 2], [2, 8], true);
    let t = task(&id);
    assert_eq!((t.s("stage"), merged(&w)), ("done", "v2".to_string()), "{} {}", t.s("msg"), t.at("failure"));
    assert_eq!(t.s("summary"), "Did v2.");
    assert_eq!(reviewer_starts(&w), 1);
}

#[test]
fn f1_with_no_newer_report_the_one_it_gave_stands_and_the_end_of_the_turn_is_merged() {
    let w = merging_world();
    let id = goes_on(&w, "claude-stop-hook-blocked", [0, 2], [2, 8], false);
    let t = task(&id);
    assert_eq!((t.s("stage"), merged(&w)), ("done", "v2".to_string()), "{} {}", t.s("msg"), t.at("failure"));
    assert_eq!(t.s("summary"), "Did v1.");
}

#[test]
fn f3_a_notice_its_program_puts_in_after_the_stop_hooks_its_answer_ends_the_turn_and_is_merged() {
    let w = merging_world();
    let id = goes_on(&w, "claude-cross-session-notice", [0, 2], [2, 7], false);
    let t = task(&id);
    assert_eq!((t.s("stage"), merged(&w)), ("done", "v2".to_string()), "{} {}", t.s("msg"), t.at("failure"));
    assert_eq!(t.at("handled").s("msg"), "msg_made_notice_2"); // what it said last is the answer to the notice
}

#[test]
fn f2_a_newer_report_stops_a_finish_line_under_way_whatever_the_conversation_says() {
    let w = world();
    w.script(json!({ "worker": [{ "status": "working" }] }));
    let id = w.add("Reports twice");
    delegate(&id);
    assert_eq!(settle(&id).s("stage"), "working");
    for state in ["ready", "blocked"] {
        let t = sw::runner::claim(&id, "finish", |_| {}).unwrap().expect("claimed");
        let mut g = sw::runner::Guard::new(&id);
        g.expect(&t, &["asks"]);
        assert!(g.check().is_ok());
        report(&id, state, "Which one?"); // nothing is written to its conversation: the report alone counts
        let e = g.check().err().map(|e| e.msg).unwrap_or_default();
        assert!(e.contains("the agent reported again") || e.contains("stage changed"), "{state}: {e}");
        sw::runner::release(&id, false);
    }
}

/// The agent's conversation file, as the fake Claude Code keeps it.
pub(super) fn conversation() -> PathBuf {
    let root = PathBuf::from(std::env::var("CLAUDE_CONFIG_DIR").unwrap()).join("projects");
    sw::agents::read_turn::find_file(&root, &|n| n.ends_with(".jsonl"), 2).into_iter().next().expect("a conversation")
}
/// It reports `ready`, then runs a command (`out` bytes of output), and its turn-end report runs before its answer is
/// on disk: the finish line takes the report and does not wait for the answer.
fn report_before_answer(out: usize) {
    let w = merging_world();
    w.script(json!({ "worker": [{ "files": { "f.txt": "v1\n" }, "commit": "v1", "note": "Did v1.", "ready": true, "hook": true }] }));
    let id = w.add("Report first");
    common::agents::ON_PROMPT.with(|c| *c.borrow_mut() = Some(Box::new(move || {
        let (file, at) = (conversation(), sw::clock::now());
        let line = |v: serde_json::Value| { use std::io::Write; let _ = std::fs::OpenOptions::new().append(true).open(&file).and_then(|mut f| writeln!(f, "{v}")); };
        line(json!({ "type": "assistant", "uuid": "a-tool", "timestamp": sw::clock::iso(at), "version": "2.1.322", "message": { "id": "msg_tool", "role": "assistant", "stop_reason": "tool_use", "content": [{ "type": "tool_use", "id": "toolu_1", "name": "Bash", "input": {} }] } }));
        line(json!({ "type": "user", "uuid": "u-tool", "timestamp": sw::clock::iso(at + 1), "version": "2.1.322", "message": { "role": "user", "content": [{ "type": "tool_result", "tool_use_id": "toolu_1", "content": "x".repeat(out) }] } }));
    })));
    delegate(&id);
    let t = settle(&id);
    assert_eq!((t.s("stage"), merged(&w)), ("done", "v1".to_string()), "{out}: {} {}", t.s("msg"), t.at("failure"));
}
#[test]
fn f5_a_report_before_its_answer_is_written_finishes_after_a_short_output() { report_before_answer(20); }
#[test]
fn f5_and_after_an_output_larger_than_what_is_read_of_the_conversation() { report_before_answer(1 << 20); }

#[test]
fn a_stop_with_no_report_starts_nothing_and_its_row_says_so() {
    let w = world();
    w.script(json!({ "worker": [{ "files": { "f.txt": "v1\n" }, "commit": "v1", "ends": "claude-finished-made", "hook": true, "ready": false }] }));
    let id = w.add("Forgets to report");
    delegate(&id);
    let t = settle(&id);
    assert_eq!((t.s("stage"), reviewer_starts(&w)), ("working", 0), "{} {}", t.s("msg"), t.at("failure"));
    assert_eq!((row(&id).s("state"), row(&id).s("note")), ("working", sw::state::NO_REPORT));
}

#[test]
fn the_last_report_wins_a_ready_after_a_blocked_finishes_a_blocked_after_a_ready_waits() {
    let w = world();
    w.script(json!({ "worker": [{ "status": "working" }, { "status": "working" }] }));
    let id = w.add("Changes its mind");
    delegate(&id);
    settle(&id);
    report(&id, "ready", "Done.");
    report(&id, "blocked", "Which format?");
    let p = task(&id).at("link").t("pane");
    at_rest(&w, &p);
    let t = settle(&id);
    assert_eq!((t.s("stage"), t.s("msg"), reviewer_starts(&w)), ("asks", "Which format?", 0));
    sw::actions::talk::tell(&id, "CSV", false).unwrap();
    report(&id, "blocked", "Which separator?");
    report(&id, "ready", "Wrote the CSV.");
    assert_eq!(task(&id).s("stage"), "working");
    at_rest(&w, &p);
    let t = settle(&id);
    assert_eq!((t.s("stage"), t.s("summary")), ("done", "Wrote the CSV."), "{} {}", t.s("msg"), t.at("failure")); // nothing changed in the repo: done as it is
}

#[test]
fn a_turn_the_human_starts_after_a_ready_cancels_it() {
    let w = world();
    w.script(json!({ "worker": [{ "status": "working" }, { "status": "working" }] }));
    let id = w.add("Told more");
    delegate(&id);
    settle(&id);
    report(&id, "ready", "Done.");
    assert!(sw::flow::ready::pending(&task(&id)));
    sw::clock::advance(5);
    sw::actions::talk::tell(&id, "Also the README.", false).unwrap();
    assert!(!sw::flow::ready::pending(&task(&id)), "the agent must report again");
    sw::clock::set(None);
}

#[test]
fn claude_code_2_1_322_its_finished_turn_its_words_and_its_tokens_are_read() {
    let file = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/endings/claude-2.1.322-finished.jsonl");
    let t = sw::agents::read_turn::read_claude(&file, sw::agents::read_turn::TAIL).expect("a turn");
    assert!(t.finished && t.error.is_empty(), "{t:?}");
    assert_eq!((t.id.as_str(), t.said.as_str(), t.model.as_str()), ("msg_made_322_2", "The critical finding from this review is…", "claude-opus-5-5"));
    assert_eq!(t.usage.as_ref().map(|u| (u.inp, u.out)), Some((2.0 + 568.0 + 351660.0, 310.0)));
    // Each reply counts once, its `api-request-blob` copy not at all.
    let n = sw::agents::read_usage::claude_tokens(&file, &serde_json::Value::Null).unwrap().f("n");
    let rows: Vec<serde_json::Value> = std::fs::read_to_string(&file).unwrap().lines().filter_map(|l| serde_json::from_str(l).ok()).collect();
    let mut by_id = std::collections::BTreeMap::new();
    for r in rows.iter().filter(|r| r.s("type") == "assistant") { let u = r.at("message").at("usage"); by_id.insert(r.at("message").t("id"), u.f("input_tokens") + u.f("cache_creation_input_tokens") + u.f("cache_read_input_tokens") + u.f("output_tokens")); }
    assert_eq!(n, by_id.values().sum::<f64>());
}

#[test]
fn claude_code_2_1_322_a_task_that_reports_ready_ends_with_what_it_said() {
    let w = cut_world("30", json!({ "worker.agent": "claude" }));
    w.script(json!({ "worker": [{ "files": { "f.txt": "v1\n" }, "commit": "v1", "ready": true, "ends": "claude-2.1.322-finished", "hook": true }] }));
    let id = w.add("On 2.1.322");
    delegate(&id);
    let t = settle(&id);
    assert_eq!(t.s("stage"), "approval", "{} {}", t.s("msg"), t.at("failure"));
    assert_eq!(t.s("summary"), "The critical finding from this review is…");
}
