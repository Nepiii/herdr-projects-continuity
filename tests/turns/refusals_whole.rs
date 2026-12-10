//! The journal of refused calls loses nothing: a call is written down with all of its input, refused or run, of each
//! program; and whatever is read after it, or cannot be, a line once written down stays, once.
use super::refusals::*;
use crate::common;
use common::*;
use serde_json::{json, Value};
use std::path::Path;
use sw::json::*;

fn inputs() -> Vec<Value> {
    let long = "é".repeat(5000);
    vec![json!({ "cmd": "ls -la" }), json!({ "command": "ls; echo 'x'\necho \"y\"" }), json!({ "command": long }), json!({ "cmd": "" }), json!({ "command": ["cp", "a.md", "b.md"], "workdir": "/w" }), json!({ "cmd": 3 }), json!({ "command": null, "cmd": ["x"] }), json!({ "q": "x", "n": 1.5 }), json!({}), json!({ "file_path": "/a", "content": "one\ntwo" })]
}
fn of(lines: &[Value], id: &str) -> Vec<(String, String)> { lines.iter().filter(|l| l.s("id") == id).map(|l| (l.t("outcome"), l.t("command"))).collect() }
#[test]
fn a_call_s_input_is_written_down_whole_refused_or_run_whatever_it_is() {
    let w = world();
    let at = |n: usize| sw::clock::iso(1795444940000 + n as i64);
    // Codex: the arguments are a text, also one that is no JSON.
    let raw: Vec<String> = inputs().iter().map(text).chain(["not json".into(), String::new(), "[1,2]".into()]).collect();
    for tool in ["exec_command", "shell", "mcp__db__write", "apply_patch"] {
        for a in &raw {
            let shell = serde_json::from_str::<Value>(a).ok().and_then(|v| ["cmd", "command"].iter().find_map(|k| v.at(k).as_str().map(String::from))).filter(|_| ["exec_command", "shell"].contains(&tool));
            let want = shell.unwrap_or(a.clone());
            let call = |id: &str, n: usize, out: &str| [json!({ "timestamp": at(n), "type": "response_item", "payload": { "type": "function_call", "name": tool, "call_id": id, "arguments": a } }), json!({ "timestamp": at(n), "type": "response_item", "payload": { "type": "function_call_output", "call_id": id, "output": out } })];
            let l = [call("r", 1, "Tool call blocked by PreToolUse hook: no. Tool: x"), call("f", 2, "Output: ok")].concat();
            let got = kept(&w, "codex", &text_of(&l));
            assert_eq!((of(&got, "r"), of(&got, "f")), (vec![("refused".into(), want.clone())], vec![("ran".into(), want)]), "{tool} {a}");
        }
    }
    for tool in ["Bash", "Monitor", "Write", "Edit", "WebFetch", "mcp__db__write"] {
        for i in inputs() {
            let want = if ["Bash", "Monitor"].contains(&tool) { i.at("command").as_str().map(String::from) } else { None }.unwrap_or(i.to_string());
            let l = [called("r", tool, i.clone()), result("r", "no", no()), called("f", tool, i.clone()), result("f", "ok", Value::Null)];
            let got = kept(&w, "claude", &text_of(&l));
            assert_eq!((of(&got, "r"), of(&got, "f")), (vec![("refused".into(), want.clone())], vec![("ran".into(), want)]), "{tool} {i}");
        }
    }
    // the words of a refusal are whole too
    let why = "z".repeat(9000);
    assert_eq!(kept(&w, "claude", &text_of(&[bash("1", "x"), result("1", &why, no())]))[0].s("why"), why);
}
#[test]
fn whatever_is_read_or_cannot_be_no_line_is_lost_or_told_twice() {
    let w = world();
    let rows: Vec<Value> = (0..4).flat_map(|k| { let i = format!("c{k}"); let mut l = [bash(&i, &format!("sleep {}", 100 + k)), result(&i, "no", no()), bash(&format!("f{k}"), "ls"), result(&format!("f{k}"), "ok", Value::Null)]; for x in l.iter_mut() { x["timestamp"] = json!(sw::clock::iso(1795444940000 + k)); } l }).collect();
    let file = w.base.join("c.jsonl");
    let clear = || { let _ = std::fs::remove_file(&file); let _ = std::fs::remove_dir_all(&file); };
    // how a read goes: that many rows, cut in the middle of a line, empty, a folder in its place, gone, not text
    let put = |how: u64| { clear(); match how { 0..=16 => std::fs::write(&file, text_of(&rows[..how as usize])).unwrap(), 17 => { let t = text_of(&rows); std::fs::write(&file, &t[..t.len() / 2]).unwrap() } 18 => std::fs::write(&file, "").unwrap(), 19 => std::fs::create_dir(&file).unwrap(), 20 => {} _ => std::fs::write(&file, [0xff, 0xfe, b'\n']).unwrap() } };
    let mut seed = 7u64;
    let mut next = |n: u64| { seed = seed.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407); (seed >> 33) % n };
    for _ in 0..12 {
        let id = w.add("Any reads");
        let mut t = task(&id); t.put("agent", "claude");
        let mut known: std::collections::BTreeMap<String, String> = Default::default();
        for _ in 0..12 {
            put(next(22));
            sw::refusals::keep(&t, Some(&file), "");
            let now = journal(&id).unwrap_or_default();
            let ids: std::collections::BTreeSet<String> = now.iter().map(|l| l.t("id")).collect();
            assert_eq!(ids.len(), now.len(), "a line told twice");
            for (i, was) in &known {
                let l = now.iter().find(|l| l.s("id") == i).unwrap_or_else(|| panic!("{i} is lost"));
                assert!(l.s("outcome") == was || was == "no answer", "{i} was {was}, is {}", l.s("outcome"));
            }
            known = now.iter().map(|l| (l.t("id"), l.t("outcome"))).collect();
        }
    }
    clear();
}
#[test]
fn a_journal_that_cannot_be_read_is_left_as_it_is_and_a_line_of_it_that_is_no_record_stays() {
    let w = world();
    let id = w.add("Its own");
    let mut t = task(&id); t.put("agent", "claude");
    let file = saved(&w, "c", &text_of(&[bash("1", "sleep 31"), result("1", "no", no())]));
    let j = sw::refusals::journal(&id);
    std::fs::write(&j, "half a line {\n").unwrap();
    sw::refusals::keep(&t, Some(&file), "");
    let now = std::fs::read_to_string(&j).unwrap();
    assert!(now.contains("half a line {\n") && now.contains("sleep 31"), "{now}");
    std::fs::write(&j, [0xff, b'\n']).unwrap();
    sw::refusals::keep(&t, Some(&file), "");
    assert_eq!(std::fs::read(&j).unwrap(), [0xff, b'\n']);
}
#[test]
fn a_chosen_attempt_adds_its_lines_to_the_task_s_own() {
    let w = world();
    let (id, kid) = (w.add("Task"), w.add("Attempt"));
    let line = |id: &str, name: &str, cmd: &str| { let mut t = task(id); t.put("agent", "claude"); sw::refusals::keep(&t, Some(&saved(&w, name, &text_of(&[bash(name, cmd), result(name, "no", no())]))), ""); };
    line(&id, "plan", "sleep 31"); line(&kid, "build", "sleep 32");
    sw::refusals::take(&id, &kid); sw::refusals::take(&id, &kid);
    let mut got: Vec<String> = journal(&id).unwrap().iter().map(|l| l.t("command")).collect(); got.sort();
    assert_eq!(got, ["sleep 31", "sleep 32"]);
    assert!(Path::new(&sw::refusals::journal(&kid)).exists());
}

fn direct(n: i64, id: &str, tool: &str, args: Value, out: &str) -> Vec<Value> {
    let at = |k: i64| sw::clock::iso(1795444940000 + n * 1000 + k);
    vec![json!({ "timestamp": at(0), "type": "response_item", "payload": { "type": "function_call", "name": tool, "call_id": id, "arguments": args.to_string() } }), json!({ "timestamp": at(500), "type": "response_item", "payload": { "type": "function_call_output", "call_id": id, "output": out } })]
}
const REFUSED: &str = "Command blocked by PreToolUse hook: no. Command: sleep 300";
fn begins(n: i64) -> Value { json!({ "timestamp": sw::clock::iso(1795444940000 + n * 1000 - 1), "type": "event_msg", "payload": { "type": "task_started" } }) }
/// A background command of a script, that ends while other calls are made: its script, and its end.
fn background(n: i64, ends: i64, cmd: &str) -> (Vec<Value>, Value) {
    let at = |k: i64| sw::clock::iso(1795444940000 + k * 1000);
    let script = vec![json!({ "timestamp": at(n), "type": "response_item", "payload": { "type": "custom_tool_call", "name": "exec", "call_id": format!("s{n}"), "input": "x" } }), json!({ "timestamp": sw::clock::iso(1795444940000 + n * 1000 + 400), "type": "response_item", "payload": { "type": "custom_tool_call_output", "call_id": format!("s{n}"), "output": [{ "type": "input_text", "text": "Script running with cell ID 3\n" }] } })];
    (script, json!({ "timestamp": at(ends), "type": "event_msg", "payload": { "type": "item_completed", "started_at_ms": 1795444940000i64 + n * 1000 + 100, "item": { "type": "CommandExecution", "id": format!("exec-{n}"), "command": ["/bin/zsh", "-lc", cmd], "status": "completed" } } }))
}
fn said(cmd: &str) -> String { json!(["/bin/zsh", "-lc", cmd]).to_string() }
#[test]
fn every_command_after_a_refusal_in_its_turn_is_there_whatever_was_polled_between() {
    let w = world();
    let poll = |n: i64| direct(n, &format!("p{n}"), "write_stdin", json!({ "session_id": 1234, "chars": "" }), "Output: still at it");
    let mut l = [direct(1, "r", "exec_command", json!({ "cmd": "sleep 300" }), REFUSED), poll(2), poll(3), direct(4, "p4", "write_stdin", json!({ "session_id": 1234 }), "Output:"), direct(5, "in", "write_stdin", json!({ "session_id": 1234, "chars": "y\n" }), "Output:")].concat();
    for k in 6..20 { l.extend(direct(k, &format!("c{k}"), "exec_command", json!({ "cmd": format!("echo {k}") }), "Output:")); }
    l.push(begins(30));
    l.extend(direct(30, "next", "exec_command", json!({ "cmd": "in the next turn" }), "Output:"));
    let mut wanted = vec![("refused".to_string(), "sleep 300".to_string()), ("ran".into(), r#"{"session_id":1234,"chars":"y\n"}"#.into())];
    wanted.extend((6..20).map(|k| ("ran".to_string(), format!("echo {k}"))));
    assert_eq!(pairs(&kept(&w, "codex", &text_of(&l))), wanted);
}
#[test]
fn a_command_that_ends_late_is_once_where_it_started_never_before_a_refusal_it_came_before() {
    let w = world();
    let (before, before_ends) = background(1, 9, "echo before");
    let (after, after_ends) = background(4, 12, "echo background");
    let l = [before, direct(2, "r", "exec_command", json!({ "cmd": "sleep 300" }), REFUSED), after, direct(5, "c1", "exec_command", json!({ "cmd": "echo 1" }), "Output:"), vec![before_ends], direct(10, "c2", "exec_command", json!({ "cmd": "echo 2" }), "Output:"), vec![after_ends], vec![begins(20)]].concat();
    assert_eq!(pairs(&kept(&w, "codex", &text_of(&l))), want(&[("refused", "sleep 300"), ("ran", &said("echo background")), ("ran", "echo 1"), ("ran", "echo 2")]));
}
/// Read once when it is over, or at any moments before: the same journal.
#[test]
fn read_once_at_the_end_or_at_any_moments_before_the_journal_is_the_same() {
    let w = world();
    let mut seed = 11u64;
    let mut next = |n: u64| { seed = seed.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407); (seed >> 33) % n };
    for round in 0..40 {
        let (mut l, mut open): (Vec<Value>, Vec<Value>) = (vec![], vec![]);
        let claude = round % 2 == 1;
        let mut at = 0i64;
        for k in 0..14i64 {
            at += 1;
            let refused = next(4) == 0;
            let id = format!("c{k}");
            if claude {
                let mut call = bash(&id, &format!("echo {k}"));
                let mut answer = result(&id, if refused { "no" } else { "ok" }, if refused { no() } else { Value::Null });
                call["timestamp"] = json!(sw::clock::iso(1795444940000 + at * 1000)); answer["timestamp"] = json!(sw::clock::iso(1795444940000 + at * 1000 + 500));
                l.push(call);
                if next(3) == 0 { open.push(answer); } else { l.push(answer); }
                if next(6) == 0 { l.push(json!({ "type": "user", "promptId": format!("t{k}"), "message": { "content": "Go on." } })); }
            } else {
                let d = direct(at, &id, "exec_command", json!({ "cmd": format!("echo {k}") }), if refused { REFUSED } else { "Output:" });
                match next(5) { 0 => { let (s, e) = background(at, at + 3, &format!("bg {k}")); l.extend(s); open.push(e); } 1 => { l.push(d[0].clone()); open.push(d[1].clone()); } _ => l.extend(d) }
                // It ran after all, as an item of its own says, once its answer is there.
                if refused && next(4) == 0 { l.push(json!({ "timestamp": sw::clock::iso(1795444940000 + at * 1000 + 900), "type": "event_msg", "payload": { "type": "item_completed", "item": { "type": "CommandExecution", "id": id, "command": ["x"] } } })); }
                if next(6) == 0 { l.push(begins(at + 1)); }
            }
            if !open.is_empty() && next(3) == 0 { l.push(open.remove(0)); }
        }
        l.extend(open);
        let (id, kind) = (w.add("Read"), if claude { "claude" } else { "codex" });
        let mut t = task(&id); t.put("agent", kind);
        for n in 0..=l.len() { if n == l.len() || next(3) == 0 { let f = saved(&w, "c", &text_of(&l[..n])); sw::refusals::keep(&t, Some(&f), ""); } }
        assert_eq!(journal(&id).unwrap_or_default(), kept(&w, kind, &text_of(&l)), "round {round}");
    }
}

#[test]
fn a_command_started_after_a_refusal_by_a_script_already_at_work_follows_it() {
    let w = world();
    // the script is asked for before the refused call; what it runs starts after the answer, and ends in the next turn
    let (script, mut end) = background(1, 12, "echo after refusal");
    end["payload"]["started_at_ms"] = json!(1795444944000i64);
    let l = [script, direct(2, "r", "exec_command", json!({ "cmd": "sleep 300" }), REFUSED), direct(5, "c", "exec_command", json!({ "cmd": "echo control" }), "Output:"), vec![begins(10), end]].concat();
    assert_eq!(pairs(&kept(&w, "codex", &text_of(&l))), want(&[("refused", "sleep 300"), ("ran", &said("echo after refusal")), ("ran", "echo control")]));
}
#[test]
fn in_doubt_of_when_it_started_a_command_is_kept_one_that_had_ended_or_of_another_turn_is_not() {
    let w = world();
    let refusal = direct(2, "r", "exec_command", json!({ "cmd": "sleep 300" }), REFUSED); // answered at 942.500
    let got = |started: Option<i64>, before: bool| {
        let (script, mut end) = background(1, 1, "echo x");
        match started { Some(ms) => end["payload"]["started_at_ms"] = json!(ms), None => { end["payload"].as_object_mut().unwrap().remove("started_at_ms"); } }
        let l = if before { [script, vec![end], refusal.clone(), vec![begins(10)]].concat() } else { [script, refusal.clone(), vec![end], vec![begins(10)]].concat() };
        kept(&w, "codex", &text_of(&l)).iter().any(|l| l.s("outcome") == "ran")
    };
    for (ms, want) in [(1795444942499, false), (1795444942500, true), (1795444942501, true), (1795444949999, true), (1795444950001, false)] { assert_eq!(got(Some(ms), false), want, "{ms}"); }
    assert!(got(None, false) && !got(None, true));
    // Claude Code writes no start: asked for together with a refused call, kept unless it was over before the refusal
    let (p, r) = (bash("p", "ls"), bash("r", "git push"));
    let (pa, ra) = (result("p", "ok", Value::Null), result("r", "no", no()));
    let n = |l: &[&Value]| kept(&w, "claude", &text_of(&l.iter().map(|x| (*x).clone()).collect::<Vec<_>>())).len();
    assert_eq!((n(&[&p, &r, &ra, &pa]), n(&[&r, &p, &ra, &pa]), n(&[&p, &r, &pa, &ra]), n(&[&p, &r, &ra])), (2, 2, 1, 2));
}
/// A direct call asked for before a refusal that starts after it stands after it; at the same moment, also.
#[test]
fn a_direct_command_stands_where_it_started_and_a_refusal_where_it_was_answered() {
    let w = world();
    for started in [1795444944100i64, 1795444942500] {
        let mut end = direct(5, "later", "", Value::Null, "").remove(0);
        end["type"] = json!("event_msg");
        end["payload"] = json!({ "type": "item_completed", "started_at_ms": started, "item": { "type": "CommandExecution", "id": "later", "command": ["/bin/zsh", "-lc", "echo after refusal"] } });
        let asked = direct(1, "later", "exec_command", json!({ "cmd": "echo after refusal" }), "");
        let l = [vec![begins(0), asked[0].clone()], direct(2, "r", "exec_command", json!({ "cmd": "sleep 300" }), REFUSED), vec![end]].concat();
        let got = kept(&w, "codex", &text_of(&l));
        assert_eq!(pairs(&got), want(&[("refused", "sleep 300"), ("ran", "echo after refusal")]));
        assert_eq!((got[0].t("at"), got[1].t("at")), (sw::clock::iso(1795444942500), sw::clock::iso(started)));
    }
    // Claude Code: a refusal at its answer, a command at its call
    let mut l = vec![bash("p", "ls"), bash("r", "git push"), bash("q", "pwd"), result("r", "no", no()), bash("z", "id")];
    for (k, x) in l.iter_mut().enumerate() { x["timestamp"] = json!(sw::clock::iso(1795444940000 + k as i64)); }
    assert_eq!(pairs(&kept(&w, "claude", &text_of(&l))), want(&[("no answer", "ls"), ("no answer", "pwd"), ("refused", "git push"), ("no answer", "id")]));
}
/// Scripts that overlap with a refusal: no command started after its answer, in its turn, is left out.
#[test]
fn whatever_overlaps_no_command_started_after_a_refusal_in_its_turn_is_left_out() {
    let w = world();
    let mut seed = 23u64;
    let mut next = |n: u64| { seed = seed.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407); ((seed >> 33) % n) as i64 };
    for round in 0..40 {
        let (from, turn_ends) = (1795444940000i64, 1795444960000i64);
        let mut l: Vec<(i64, Vec<Value>)> = vec![(0, vec![begins(0)]), (turn_ends - 1 - from, vec![begins(20)])];
        let over = 6000 + next(4000);
        let mut refusal = direct(0, "r", "exec_command", json!({ "cmd": "sleep 300" }), REFUSED);
        refusal[0]["timestamp"] = json!(sw::clock::iso(from + over - next(3000))); refusal[1]["timestamp"] = json!(sw::clock::iso(from + over));
        l.push((sw::agents::read_turn::when(refusal[0].at("timestamp")) - from, vec![refusal[0].clone()])); l.push((over, vec![refusal[1].clone()]));
        let (mut due, mut order) = (vec![], vec![(over, "sleep 300".to_string())]);
        for k in 0..12i64 {
            let asked = next(19000);
            let started = if next(5) == 0 { over } else { (asked + next(9000)).min(24000) };
            let started = if k % 3 == 0 { started.max(asked) } else { started }; // a direct call is asked for before it starts
            let ends = started + next(9000);
            let (mut script, mut end) = background(k, 0, &format!("echo {k}"));
            script[0]["timestamp"] = json!(sw::clock::iso(from + asked)); script[1]["timestamp"] = json!(sw::clock::iso(from + asked + 10));
            end["timestamp"] = json!(sw::clock::iso(from + ends)); end["payload"]["started_at_ms"] = json!(from + started);
            // some are direct calls: asked for where the script would be, in the turn
            let own = k % 3 != 0;
            let cmd = if own { said(&format!("echo {k}")) } else { format!("echo {k}") };
            if own { l.push((asked, vec![script[0].clone()])); l.push((asked + 10, vec![script[1].clone()])); }
            else { let mut d = direct(0, &format!("d{k}"), "exec_command", json!({ "cmd": cmd }), "Output:"); d[0]["timestamp"] = json!(sw::clock::iso(from + asked)); end["payload"]["item"]["id"] = json!(format!("d{k}")); l.push((asked, vec![d[0].clone()])); }
            l.push((ends, vec![end]));
            if (started >= over || (!own && asked > over)) && (!own || from + started < turn_ends - 1) { due.push(cmd.clone()); order.push((started, cmd)); }
            else if started < over { assert!(ends >= started); }
        }
        l.sort_by_key(|x| x.0);
        let got = kept(&w, "codex", &text_of(&l.into_iter().flat_map(|x| x.1).collect::<Vec<_>>()));
        let mut ran: Vec<String> = got.iter().filter(|l| l.s("outcome") == "ran").map(|l| l.t("command")).collect();
        ran.sort(); due.sort();
        assert_eq!(ran, due, "round {round}");
        order.sort_by_key(|x| x.0);
        assert_eq!(got.iter().map(|l| (sw::agents::read_turn::when(l.at("at")) - from, l.t("command"))).map(|x| x.0).collect::<Vec<_>>(), order.iter().map(|x| x.0).collect::<Vec<_>>(), "round {round}");
        for (t, c) in &order { assert!(got.iter().any(|l| l.s("command") == c && sw::agents::read_turn::when(l.at("at")) - from == *t), "round {round}: {c}"); }
        let at: Vec<i64> = got.iter().map(|l| sw::agents::read_turn::when(l.at("at"))).collect();
        assert!(at.windows(2).all(|x| x[0] <= x[1]), "round {round}: {at:?}");
    }
}
