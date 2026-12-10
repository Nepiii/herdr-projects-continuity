//! The journal of a task's refused calls: read from its agent's saved conversation (the recorded shapes of Claude Code
//! and of Codex), kept with the task, joined to what the reviewer is given; a task with no refusal adds nothing there.
use crate::common;
use common::agents::ON_PROMPT;
use common::*;
use serde_json::{json, Value};
use std::cell::RefCell;
use std::path::{Path, PathBuf};
use std::rc::Rc;
use sw::json::*;
use sw::store::files::{artifacts_dir, dir_of};

const FILE: &str = "refusals.jsonl";
pub fn rows(text: &str) -> Vec<Value> { text.lines().map(|l| serde_json::from_str(l).unwrap()).collect() }
pub fn journal(id: &str) -> Option<Vec<Value>> { std::fs::read_to_string(dir_of(id).join(FILE)).ok().map(|s| rows(&s)) }
pub fn pairs(lines: &[Value]) -> Vec<(String, String)> { lines.iter().map(|l| (l.t("outcome"), l.t("command"))).collect() }
pub fn want(list: &[(&str, &str)]) -> Vec<(String, String)> { list.iter().map(|(o, c)| (o.to_string(), c.to_string())).collect() }
fn claude_world() -> World { world_with(Opts { repo: true, settings: json!({ "worker.agent": "claude", "reviewer.agent": "claude" }), ..Default::default() }) }
/// A task whose agent's conversation ends as this fixture, reviewed. What its reviewer had at the moment of its brief:
/// the file in its folder, and the brief's words.
fn reviewed(w: &World, ends: &str) -> (String, Option<String>, String) {
    w.script(json!({ "worker": [{ "files": { "f.txt": "v1\n" }, "commit": "v1", "ends": ends }], "reviewer": [{ "verdict": { "meets": true, "findings": [], "text": "Looks right." } }] }));
    let id = w.add("Wait for it");
    let had: Rc<RefCell<Option<(Option<String>, String)>>> = Default::default();
    let (into, me) = (had.clone(), id.clone());
    let fake = w.fake.clone();
    let look = move || {
        let t = task(&me);
        let pane = t.at("link").at("reviewer").t("pane");
        let brief = fake.st.borrow().arr("panes").iter().find(|p| p.s("pane_id") == pane).map(|p| p.at("agent").arr("prompts").iter().map(text).collect::<String>()).unwrap_or_default();
        *into.borrow_mut() = Some((std::fs::read_to_string(sw::flow::task::review_dir(&t).join(FILE)).ok(), brief));
    };
    // The prompt after the agent's own is the reviewer's.
    ON_PROMPT.with(|c| *c.borrow_mut() = Some(Box::new(move || ON_PROMPT.with(|c| *c.borrow_mut() = Some(Box::new(look))))));
    delegate(&id);
    let t = settle(&id);
    assert_eq!(t.s("stage"), "approval", "{}", t.at("failure"));
    let (file, brief) = had.borrow_mut().take().expect("the reviewer was given its brief");
    (id, file, brief)
}
#[test]
fn a_refused_sleep_300_then_three_sleeps_of_30_are_four_lines_given_to_the_reviewer() {
    let w = claude_world();
    let (id, file, brief) = reviewed(&w, "claude-sleep-refused-made");
    let lines = journal(&id).expect("a journal");
    assert_eq!(pairs(&lines), want(&[("refused", "sleep 300"), ("ran", "sleep 30"), ("refused", "sleep 30"), ("refused", "sleep 30")]));
    assert!(lines[0].s("why").contains("Blocked: standalone sleep 300"));
    assert_eq!(rows(&file.expect("in the reviewer's folder")), lines);
    assert!(brief.contains(&format!("review/{FILE}")) && brief.contains("4 lines"), "{brief}");
    // the copy is no evidence of the review's; the journal stays with the task
    assert!(!artifacts_dir(&id).join(FILE).exists());
}
#[test]
fn a_task_with_no_refusal_adds_nothing_to_what_the_reviewer_is_given() {
    let w = claude_world();
    let (id, file, brief) = reviewed(&w, "claude-finished-made");
    assert!(brief.contains("adversarial reviewer"));
    assert!(journal(&id).is_none() && file.is_none() && !brief.contains("refus"), "{brief}");
}

pub fn fixture(name: &str) -> String { std::fs::read_to_string(Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/refusals").join(format!("{name}.jsonl"))).unwrap() }
pub fn saved(w: &World, name: &str, text: &str) -> PathBuf { let f = w.base.join(format!("{name}.jsonl")); std::fs::write(&f, text).unwrap(); f }
/// The journal of a task of this program, with this conversation.
pub fn kept(w: &World, kind: &str, text: &str) -> Vec<Value> {
    let id = w.add("Read");
    let mut t = task(&id); t.put("agent", kind);
    sw::refusals::keep(&t, Some(&saved(w, "c", text)), "");
    journal(&id).unwrap_or_default()
}
#[test]
fn every_recorded_refusal_of_claude_code_is_kept_its_own_a_hook_s_and_a_rule_s() {
    let w = world();
    let refused = |name: &str| kept(&w, "claude", &fixture(name)).into_iter().filter(|l| l.s("outcome") == "refused").map(|l| l.t("command")).collect::<Vec<_>>();
    // its own wait filter, a hook that exits with 2, the production guard, a `deny` rule on Write
    assert_eq!(refused("claude-2.1.330-a"), ["sleep 300", "echo exit two", "git push origin main", r#"{"file_path":"/work/clw/no.txt","content":"x"}"#]);
    // the board's wait filter, a `deny` rule on Bash, the guard of the board's own folder
    assert_eq!(refused("claude-2.1.330-b"), ["sleep 300", "sleep 300 && echo a", "echo a; sleep 40", "touch zz", "echo x > /work/clw/board/a"]);
    assert_eq!(pairs(&kept(&w, "claude", &fixture("claude-2.1.330-b")))[5..], want(&[("ran", "sleep 20"), ("ran", "echo end")])[..]);
}
#[test]
fn every_recorded_refusal_of_a_direct_call_of_codex_is_kept_and_none_of_a_script() {
    let w = world();
    let direct = kept(&w, "codex", &fixture("codex-0.171.0-function"));
    assert_eq!(pairs(&direct), want(&[("refused", "sleep 300"), ("ran", "echo ok"), ("refused", "echo exit two"), ("refused", "git push origin main")]));
    // Nothing of a script: Codex writes nothing down that proves a refusal in it.
    assert!(kept(&w, "codex", &fixture("codex-0.171.0-script")).is_empty());
}
pub fn called(id: &str, tool: &str, input: Value) -> Value { json!({ "type": "assistant", "timestamp": "2026-11-23T10:00:00.000Z", "message": { "content": [{ "type": "tool_use", "id": id, "name": tool, "input": input }] } }) }
pub fn result(id: &str, says: &str, decision: Value) -> Value { json!({ "type": "user", "timestamp": "2026-11-23T10:00:00.000Z", "permissionDecision": decision, "message": { "content": [{ "type": "tool_result", "tool_use_id": id, "content": says, "is_error": true }] } }) }
pub fn text_of(lines: &[Value]) -> String { lines.iter().map(|l| format!("{l}\n")).collect() }
pub fn no() -> Value { json!({ "decision": "reject", "source": "hook", "reasonType": "hook", "reasonCode": "hook:PreToolUse" }) }
pub fn bash(id: &str, cmd: &str) -> Value { called(id, "Bash", json!({ "command": cmd })) }

#[test]
fn words_quoted_in_an_output_are_no_refusal_nor_is_a_call_the_human_turned_down() {
    let w = world();
    let quoted = text_of(&[bash("1", "cat log"), result("1", "Exit code 1\nPreToolUse:Bash hook error: Refused: sleep 300", Value::Null), bash("2", "cat b"), result("2", "Exit code 1\n<tool_use_error>Blocked: sleep", Value::Null)]);
    assert!(kept(&w, "claude", &quoted).is_empty());
    let mut turned = result("1", "The user doesn't want to proceed", json!({ "decision": "reject", "reasonType": "rule", "reasonCode": "rule:userSettings" })); turned["toolDenialKind"] = json!("user-rejected");
    assert!(kept(&w, "claude", &text_of(&[bash("1", "x"), turned])).is_empty());
    let codex = json!({ "type": "response_item", "payload": { "type": "function_call_output", "call_id": "1", "output": "Output:\nCommand blocked by PreToolUse hook: no. Command: ls" } });
    assert!(kept(&w, "codex", &text_of(&[codex])).is_empty());
    assert!(kept(&w, "pi", &quoted).is_empty() && kept(&w, "claude", "").is_empty() && kept(&w, "claude", "not json \"tool_use\"\n").is_empty());
}
#[test]
fn what_follows_is_every_call_that_runs_or_writes_after_the_answer_in_the_same_turn() {
    let w = world();
    let mut l = vec![bash("early", "sleep 1"), bash("r", "git push"), result("early", "", Value::Null), result("r", "no", no())];
    for (k, f) in ["a", "b", "c"].iter().enumerate() { l.push(called(&format!("read{k}"), "Read", json!({ "file_path": f }))); }
    l.extend([called("w", "Write", json!({ "file_path": "p.sh" })), bash("x", "sh p.sh"), bash("y", "ls"), bash("z", "late")]);
    assert_eq!(pairs(&kept(&w, "claude", &text_of(&l))), want(&[("refused", "git push"), ("no answer", r#"{"file_path":"p.sh"}"#), ("no answer", "sh p.sh"), ("no answer", "ls"), ("no answer", "late")]));
    // the next turn is another one, by its prompt's id or by its prompt
    let prompt = |id: &str| json!({ "type": "user", "timestamp": "2026-11-23T10:00:00.000Z", "promptId": id, "message": { "content": "Go on." } });
    for (one, two) in [("p1", "p2"), ("", "")] {
        let l = [prompt(one), bash("r", "git push"), result("r", "no", no()), bash("x", "ls"), result("x", "ok", Value::Null), prompt(two), bash("n", "sh p.sh")];
        assert_eq!(pairs(&kept(&w, "claude", &text_of(&l))), want(&[("refused", "git push"), ("ran", "ls")]));
    }
}
#[test]
fn a_helper_s_refusals_are_the_task_s_too() {
    let w = world();
    let id = w.add("Helped");
    let file = saved(&w, "main", &text_of(&[bash("1", "ls")]));
    let dir = w.base.join("main").join("subagents");
    std::fs::create_dir_all(&dir).unwrap();
    std::fs::write(dir.join("agent-x.jsonl"), text_of(&[bash("h", "vercel deploy"), result("h", "no", no())])).unwrap();
    let mut t = task(&id); t.put("agent", "claude");
    sw::refusals::keep(&t, Some(&file), "");
    let got = journal(&id).unwrap();
    assert_eq!((pairs(&got), got[0].s("conversation")), (want(&[("refused", "vercel deploy")]), "agent-x"));
}
#[test]
fn the_journal_keeps_what_another_conversation_left_and_tells_each_call_once() {
    let w = world();
    let id = w.add("Handed over");
    let mut t = task(&id); t.put("agent", "claude");
    let one = [bash("1", "sleep 31"), result("1", "no", no()), bash("2", "ls")];
    let file = saved(&w, "one", &text_of(&one));
    sw::refusals::keep(&t, Some(&file), "");
    sw::refusals::keep(&t, Some(&file), "");
    assert_eq!(pairs(&journal(&id).unwrap()), want(&[("refused", "sleep 31"), ("no answer", "ls")]));
    // the second call has its answer now; then another agent has the task, and the first one's conversation is gone
    saved(&w, "one", &text_of(&[&one[..], &[result("2", "ok", Value::Null)]].concat()));
    sw::refusals::keep(&t, Some(&file), "");
    std::fs::remove_file(&file).unwrap();
    let mut codex = t.clone(); codex.put("agent", "codex");
    sw::refusals::keep(&codex, Some(&saved(&w, "two", &fixture("codex-0.171.0-function"))), "");
    sw::refusals::keep(&t, Some(&file), "");
    let got = pairs(&journal(&id).unwrap());
    assert_eq!((got.len(), &got[..2]), (6, &want(&[("refused", "sleep 31"), ("ran", "ls")])[..]));
}
#[test]
fn the_chosen_attempt_s_journal_is_the_task_s() {
    let w = world_with(Opts { repo: true, settings: json!({ "worker.agent": "claude", "merge.pr": false, "merge.by": "you" }), ..Default::default() });
    w.script(json!({ "worker": [{ "files": { "f.txt": "v1\n" }, "commit": "v1", "ends": "claude-sleep-refused-made" }, { "files": { "f.txt": "v2\n" }, "commit": "v2", "ends": "claude-finished-made" }], "picker": [{ "comparison": { "pick": "A", "why": "Smaller." } }] }));
    let id = w.add("Twice");
    delegate_with(&id, json!({ "attempts.by": 2 }));
    settle_all(&id);
    assert!(journal(&id).is_none());
    sw::attempts::settle::pick(&id, "A").unwrap();
    assert_eq!(journal(&id).expect("the attempt's")[0].s("command"), "sleep 300");
}
