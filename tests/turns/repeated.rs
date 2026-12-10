//! The same Bash command failing 3 times in a row the same way in one conversation (agents/repeated.rs): the program
//! itself, as a Claude Code agent's PostToolUseFailure hook runs it, adds "change d'approche ou signale-toi bloqué" next
//! to the third error, and nothing for a failure that differs, a success in between, another conversation or a stop.
use crate::common;
use common::*;
use serde_json::{json, Value};
use std::io::Write;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use sw::json::*;

fn task_folder(w: &World) -> PathBuf {
    let d = w.base.join(format!("hp-{}", sw::agents::scratch::uid())).join("abc123").join("T-1");
    std::fs::create_dir_all(&d).unwrap();
    d
}
/// What the hook adds to the agent's context after this end of a command, if anything.
fn ended(tmp: &Path, session: &str, cmd: &str, error: Option<&str>) -> Option<String> {
    let mut input = json!({ "session_id": session, "hook_event_name": "PostToolUse", "tool_name": "Bash", "tool_input": { "command": cmd } });
    if let Some(e) = error { input["hook_event_name"] = json!("PostToolUseFailure"); input["error"] = json!(e); }
    said(tmp, &input)
}
fn said(tmp: &Path, input: &Value) -> Option<String> {
    let mut c = Command::new(env!("CARGO_BIN_EXE_herdr-projects"));
    let mut child = c.arg("wait-guard").env("TMPDIR", tmp).stdin(Stdio::piped()).stdout(Stdio::piped()).spawn().unwrap();
    child.stdin.take().unwrap().write_all(input.to_string().as_bytes()).unwrap();
    let o = child.wait_with_output().unwrap();
    assert!(o.status.success());
    let said = String::from_utf8(o.stdout).unwrap();
    if said.trim().is_empty() { return None; }
    let d: Value = serde_json::from_str(&said).unwrap();
    assert_eq!(d.at("hookSpecificOutput").s("hookEventName"), "PostToolUseFailure");
    Some(d.at("hookSpecificOutput").t("additionalContext"))
}

#[test]
fn real_programs_the_third_identical_failure_of_a_command_is_told_to_change_approach() {
    let w = world();
    let d = task_folder(&w);
    let fail = |s: &str, cmd: &str, e: &str| ended(&d, s, cmd, Some(e));
    assert_eq!(fail("s", "npm test", "Exit code 1\nexpected 2, got 3"), None);
    assert_eq!(fail("s", "npm test", "Exit code 1\nexpected 2, got 4"), None);
    let said = fail("s", "npm test", "Exit code 1\nexpected 2, got 5").expect("the third is answered");
    assert!(said.contains("3 fois") && said.contains("(Exit code 1)") && said.contains(sw::agents::repeated::MESSAGE), "{said}");
    // a failure of another kind starts over; a success in between too; another conversation counts on its own
    assert_eq!(fail("s", "cargo build", "Exit code 101"), None);
    assert_eq!(fail("s", "cargo build", "Exit code 2"), None);
    assert_eq!(fail("s", "cargo build", "Exit code 2"), None);
    assert_eq!(ended(&d, "s", "cargo build", None), None);
    assert_eq!(fail("s", "cargo build", "Exit code 2"), None);
    assert_eq!(fail("other", "cargo build", "Exit code 2"), None);
    assert_eq!(fail("s", "cargo build", "Exit code 2"), None);
    assert!(fail("s", "cargo build", "Exit code 2").is_some());
}

#[test]
fn real_programs_a_command_stopped_by_hand_is_no_failure_of_it() {
    let w = world();
    let d = task_folder(&w);
    let stop = json!({ "session_id": "s", "hook_event_name": "PostToolUseFailure", "tool_name": "Bash", "tool_input": { "command": "make" }, "error": "Exit code 130", "is_interrupt": true });
    for _ in 0..2 { assert_eq!(ended(&d, "s", "make", Some("Exit code 130")), None); }
    assert_eq!(said(&d, &stop), None, "a stop is not the third");
    assert!(ended(&d, "s", "make", Some("Exit code 130")).is_some(), "this is");
}
