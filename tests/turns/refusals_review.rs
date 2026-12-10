//! The journal of refused calls where it was found wrong: a Codex script that quotes a refusal or catches one,
//! calls that were asked for before a refusal and end after it, and an attempt chosen while another one was.
use super::refusals::*;
use crate::common;
use common::*;
use serde_json::{json, Value};
use sw::json::*;

fn codex_rows(which: &str) -> Vec<Value> { rows(&fixture(&format!("codex-0.171.0-{which}"))) }

#[test]
fn printed_text_is_not_a_codex_refusal() {
    let w = world();
    let script = codex_rows("script");
    let mut input = script[4].clone();
    let mut output = script[6].clone();
    let words = "Command blocked by PreToolUse hook: quoted example. Command: echo hi";
    input["payload"]["input"] = json!(format!("text({})", json!(words)));
    output["payload"]["output"].as_array_mut().unwrap().truncate(2);
    output["payload"]["output"][1]["text"] = json!(words);
    assert_eq!(pairs(&kept(&w, "codex", &text_of(&[input, output]))), want(&[]));
}

#[test]
fn old_codex_call_finishing_late_is_not_a_retry() {
    let w = world();
    let mut direct = codex_rows("function");
    direct[2]["timestamp"] = json!("2026-11-23T14:41:55.300Z"); // echo ok was asked before the refusal was returned
    direct[3]["payload"]["started_at_ms"] = json!(1795444915300i64); // and started before it
    let reordered = [direct[0].clone(), direct[2].clone(), direct[1].clone(), direct[3].clone(), direct[4].clone()];
    assert_eq!(pairs(&kept(&w, "codex", &text_of(&reordered))), want(&[("refused", "sleep 300")]));
}

#[test]
fn rejected_attempt_selection_does_not_replace_journal() {
    let w = world_with(Opts { repo: true, settings: json!({ "worker.agent": "claude", "merge.pr": false, "merge.by": "you" }), ..Default::default() });
    w.script(json!({ "worker": [{ "files": { "f.txt": "v1\n" }, "commit": "v1", "ends": "claude-sleep-refused-made" }, { "files": { "f.txt": "v2\n" }, "commit": "v2", "ends": "claude-sleep-refused-made" }], "picker": [{ "comparison": { "pick": "A", "why": "Smaller." } }] }));
    let id = w.add("Twice");
    delegate_with(&id, json!({ "attempts.by": 2 }));
    settle_all(&id);
    let b = sw::store::attempts::attempts_of(&task(&id)).into_iter().find(|c| c.s("letter") == "B").unwrap();
    assert_eq!(b.s("stage"), "tried");
    let unique = text_of(&[bash("unique-b", "sleep 55"), result("unique-b", "no", no())]);
    sw::refusals::keep(&b, Some(&saved(&w, "losing", &unique)), "");
    sw::attempts::settle::pick(&id, "A").unwrap();
    assert_eq!(task(&id).at("picked").s("letter"), "A");
    let before = pairs(&journal(&id).unwrap());
    assert!(!before.iter().any(|(_, s)| s == "sleep 55"));
    let e = sw::attempts::adopt::adopt(&id, "B", "you").unwrap_err();
    assert!(e.msg.contains("chosen already"), "{}", e.msg);
    assert_eq!(pairs(&journal(&id).unwrap()), before);
}

/// The recorded script that caught a refusal, with this input, this output text, and these commands run in it.
fn script(input: &str, says: &[&str], ran: &[&str]) -> Vec<Value> {
    let three = codex_rows("script")[4..7].to_vec();
    let mut l = vec![three[0].clone()];
    l[0]["payload"]["input"] = json!(input);
    for (k, c) in ran.iter().enumerate() { let mut e = three[1].clone(); e["payload"]["item"]["id"] = json!(format!("exec-{k}")); e["payload"]["item"]["command"][2] = json!(c); l.push(e); }
    let mut out = three[2].clone();
    let head = out["payload"]["output"][0].clone();
    out["payload"]["output"] = json!([&[head][..], &says.iter().map(|s| json!({ "type": "input_text", "text": s })).collect::<Vec<_>>()[..]].concat());
    l.push(out);
    l
}
const NO: &str = "Command blocked by PreToolUse hook: no. Command: sleep 300";
#[test]
fn nothing_a_codex_script_says_or_may_have_tried_is_a_refusal() {
    let w = world();
    let got = |input: &str, says: &[&str], ran: &[&str]| pairs(&kept(&w, "codex", &text_of(&script(input, says, ran))));
    // the review's four scripts: caught by a variable, caught and printed, an exception before the call, never reached
    assert!(got("const command = 'sleep 300'; try { await tools.exec_command({cmd:command}); } catch (e) { text('caught'); } await tools.exec_command({cmd:'echo fine'});", &["caught"], &["echo fine"]).is_empty());
    assert!(got("const command = 'echo before'; await tools.exec_command({cmd:command}); try { await tools.exec_command({cmd:'sleep 300'}); } catch (e) { text(String(e)); } await tools.exec_command({cmd:'echo second'});", &[NO], &["echo before", "echo second"]).is_empty());
    assert!(got("try { JSON.parse('invalid'); await tools.exec_command({cmd:'sleep 300'}); } catch (e) { text(e.name); }", &["SyntaxError"], &[]).is_empty());
    assert!(got("if (false) { await tools.exec_command({cmd:'sleep 300'}); } text(NO);", &[NO], &[]).is_empty());
    assert!(got("text(NO)", &[&format!("Script error:\n{NO}")], &[]).is_empty());
    // a script that failed on something else, with those words printed before
    let mut l = script("text(NO); null.x", &[&format!("Script error:\n{NO}"), "Script error:\nTypeError: null"], &[]);
    l[1]["payload"]["output"][0]["text"] = json!("Script failed\nWall time 0.1 seconds");
    assert!(kept(&w, "codex", &text_of(&l)).is_empty());
}
#[test]
fn a_command_of_an_older_script_that_ends_after_a_refusal_is_not_what_followed_it() {
    let w = world();
    let mut old = script("const r = await tools.exec_command({cmd:'npm test'}); text(r.output);", &[], &["npm test"]);
    let late = { let mut e = old.remove(1); e["timestamp"] = json!("2026-11-23T14:43:00.000Z"); e["payload"]["started_at_ms"] = json!(1795444910000i64); e };
    for l in old.iter_mut() { l["payload"]["call_id"] = json!("old"); }
    old[1]["payload"]["output"] = json!([{ "type": "input_text", "text": "Script running with cell ID 3\n" }]);
    let direct = codex_rows("function");
    let l = [&old[..], &direct[..2], &[late]].concat();
    assert_eq!(pairs(&kept(&w, "codex", &text_of(&l))), want(&[("refused", "sleep 300")]));
}
#[test]
fn the_error_a_codex_script_ended_on_is_no_refusal_hook_s_or_its_own() {
    let w = world();
    let failed = |input: &str| { let mut l = script(input, &[&format!("Script error:\n{NO}")], &[]); l[1]["payload"]["output"][0]["text"] = json!("Script failed\nWall time 0.0 seconds\nOutput:\n"); l };
    for input in ["await tools.exec_command({cmd:c})", "throw x", "await new Promise((ok, fail) => fail(x))"] { assert!(kept(&w, "codex", &text_of(&failed(input))).is_empty(), "{input}"); }
    // the same when it went on in the background, and its answer comes with a wait
    let mut l = failed("await tools.exec_command({cmd:c})");
    let mut end = l[1].clone();
    l[1]["payload"]["output"] = json!([{ "type": "input_text", "text": "Script running with cell ID 7\nWall time 1 seconds" }]);
    l.push(json!({ "timestamp": "2026-11-23T14:42:30.000Z", "type": "response_item", "payload": { "type": "function_call", "name": "wait", "arguments": "{\"cell_id\":\"7\"}", "call_id": "w" } }));
    end["payload"]["call_id"] = json!("w"); end["payload"]["type"] = json!("function_call_output"); end["timestamp"] = json!("2026-11-23T14:42:31.000Z");
    l.push(end);
    assert!(kept(&w, "codex", &text_of(&l)).is_empty());
}
#[test]
fn calls_of_one_script_that_overlap_follow_in_the_order_they_started() {
    let w = world();
    let mut l = codex_rows("function")[..2].to_vec(); // a direct call, refused
    let next = script("four at once", &[], &["echo fourth", "echo third", "echo second", "echo first"]);
    for (k, mut e) in next.into_iter().enumerate() {
        e["timestamp"] = json!(format!("2026-11-23T14:42:{}.000Z", 20 + k));
        if e["payload"]["item"].is_object() { e["payload"]["started_at_ms"] = json!(1795444940400i64 - 100 * k as i64); e["payload"]["item"]["id"] = json!(format!("next-{k}")); } else { e["payload"]["call_id"] = json!("next"); }
        l.push(e);
    }
    // the first starts in the very millisecond of the refusal's answer, and its script was asked for after it
    l[1]["timestamp"] = json!(sw::clock::iso(1795444940000)); l[2]["timestamp"] = json!(sw::clock::iso(1795444940000));
    assert_eq!(pairs(&kept(&w, "codex", &text_of(&l))), want(&[("refused", "sleep 300"), ("ran", r#"["/bin/zsh","-lc","echo first"]"#), ("ran", r#"["/bin/zsh","-lc","echo second"]"#), ("ran", r#"["/bin/zsh","-lc","echo third"]"#), ("ran", r#"["/bin/zsh","-lc","echo fourth"]"#)]));
}
/// Whatever a hook says, the command of a refused call is the call's own, found by its id; the words are only the reason.
#[test]
fn the_command_is_always_the_recorded_call_s_whatever_the_diagnostic_says() {
    let w = world();
    let says = ["Example. Command: a diagnostic label", "", ". Command: ", "a. Command: b. Command: c", "two\nlines\n. Command: x", "\"quoted\" 'and' `ticked`", "` rejected: no", "é… \u{1f600}", "Script failed", ". Tool: Bash"];
    let commands = ["echo BLOCK", "echo 'x. Command: y'", "printf 'a\nb'", "echo \"q\" `date`", ""];
    let n = says.len() * commands.len();
    let (mut codex, mut claude, mut wanted) = (vec![], vec![], vec![]);
    for (k, (d, c)) in says.iter().flat_map(|d| commands.iter().map(move |c| (d, c))).enumerate() {
        let id = format!("call_{k}");
        let words = if k % 2 == 0 { format!("Command blocked by PreToolUse hook: {d}. Command: {c}") } else { format!("exec_command failed: CreateProcess {{ message: {:?} }}", format!("Rejected({:?})", format!("`/bin/zsh -lc {c}` rejected: {d}"))) };
        let at = sw::clock::iso(1795444940000 + k as i64);
        codex.push(json!({ "timestamp": at, "type": "response_item", "payload": { "type": "function_call", "name": "exec_command", "call_id": id, "arguments": json!({ "cmd": c }).to_string() } }));
        codex.push(json!({ "timestamp": at, "type": "response_item", "payload": { "type": "function_call_output", "call_id": id, "output": words } }));
        let (mut asked, mut said) = (bash(&id, c), result(&id, &format!("PreToolUse:Bash hook error: {d}. Command: other"), no()));
        asked["timestamp"] = json!(at); said["timestamp"] = json!(at);
        claude.extend([asked, said]);
        wanted.push((id, c.to_string(), words));
    }
    let got = |kind: &str, l: &[Value]| kept(&w, kind, &text_of(l)).iter().filter(|l| l.s("outcome") == "refused").map(|l| (l.t("id"), l.t("command"), l.t("why"))).collect::<Vec<_>>();
    let (mine, theirs) = (got("codex", &codex), got("claude", &claude));
    assert_eq!((mine.len(), theirs.len()), (n, n));
    assert_eq!(mine, wanted);
    assert_eq!(theirs.iter().map(|x| (&x.0, &x.1)).collect::<Vec<_>>(), wanted.iter().map(|x| (&x.0, &x.1)).collect::<Vec<_>>());
}
#[test]
fn a_direct_call_that_ran_is_not_refused_whatever_it_gives_back() {
    let w = world();
    let mut l = codex_rows("function")[2..5].to_vec();
    l[2]["payload"]["output"] = json!(NO);
    assert!(kept(&w, "codex", &text_of(&l)).is_empty());
}
/// Other tools of Codex's: the command as the call has it.
#[test]
fn a_refused_call_of_another_codex_tool_has_its_own_input() {
    let w = world();
    let one = |call: Value| { let out = json!({ "timestamp": "2026-11-23T14:42:01.000Z", "type": "response_item", "payload": { "type": "function_call_output", "call_id": "c", "output": "Tool call blocked by PreToolUse hook: no. Tool: other" } }); kept(&w, "codex", &text_of(&[json!({ "timestamp": "2026-11-23T14:42:00.000Z", "type": "response_item", "payload": call }), out])) };
    let said = |l: Vec<Value>| (l[0].t("tool"), l[0].t("command"));
    assert_eq!(said(one(json!({ "type": "function_call", "name": "mcp__db__write", "call_id": "c", "arguments": "{\"q\":\"x\"}" }))), ("mcp__db__write".into(), "{\"q\":\"x\"}".into()));
    assert_eq!(said(one(json!({ "type": "custom_tool_call", "name": "apply_patch", "call_id": "c", "input": "*** Begin Patch" }))), ("apply_patch".into(), "*** Begin Patch".into()));
    assert_eq!(said(one(json!({ "type": "function_call", "name": "shell", "call_id": "c", "arguments": "{\"command\":[\"bash\",\"-lc\",\"ls\"]}" }))), ("shell".into(), "{\"command\":[\"bash\",\"-lc\",\"ls\"]}".into()));
}
