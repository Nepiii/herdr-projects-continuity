//! The guard against waiting in the shell (agents/wait_guard.rs): a Claude Code agent is started with a PreToolUse hook
//! on Bash that refuses a sleep of more than 30 seconds and a loop that sleeps between its checks, and lets everything
//! else through: a short pause, the word sleep in quotes or as an argument, a here-document, input it cannot read.
use crate::common;
use common::*;
use serde_json::{json, Value};
use std::path::Path;
use sw::agents::wait_guard::{decision, refusal};
use sw::json::*;

fn refused(cmd: &str) -> bool { refusal(cmd).is_some() }

#[test]
fn a_long_sleep_and_a_polling_loop_are_refused_and_a_short_pause_is_not() {
    for cmd in ["sleep 300", "sleep 31", "sleep 1m", "sleep 5m", "sleep 1h", "sleep 1m 30s", "sleep infinity", "/bin/sleep 120", "cd x && sleep 60 && gh pr view",
        "while true; do gh run view 12; sleep 60; done", "while …; do …; sleep 60; done", "until test -f done.txt; do sleep 5; done", "for i in 1 2 3; do curl -s x || sleep 2; done",
        "while sleep 10; do date; done", "while true\ndo\n  check\n  sleep 20\ndone", "x=$(sleep 400)", "echo `sleep 90`", "(sleep 45; echo hi) &",
        // Redirections are not durations.
        "sleep 300 >/dev/null", "sleep 60 2>&1", "sleep 300 > /dev/null 2>&1", "sleep 120 </dev/null", "sleep 90 &>/dev/null", "sleep 40 >>log",
        // A substitution inside double quotes runs all the same.
        "while true; do echo \"$(sleep 60)\"; done", "echo \"now $(sleep 300)\"", "echo \"`sleep 99`\"", "sleep 300 >\"my log.txt\"", "sleep 300 >'my log.txt'", "sleep 300 > my\\ log.txt", "sleep 300 2>\"a b\" >'c d'",
        "while true; do echo \"$(printf ')'; sleep 60)\"; done", "while true; do echo \"$(printf \")\"; sleep 60)\"; done", "while true; do echo \"$(printf \\); sleep 60)\"; done", "x=$(echo ')'; sleep 99)", "x=\"$(echo \"$(sleep 50)\")\""] {
        assert!(refused(cmd), "should be refused: {cmd}");
    }
    for cmd in ["sleep 5", "sleep 30", "sleep 0.5", "sleep 30s", "sleep $n", "grep -n \"sleep 300\" f", "echo 'sleep 300'", "git commit -m \"fix: no sleep 300 loop\"",
        "rg sleep crates", "sleep 5 >\"my log.txt\"", "echo \"$(printf ')') sleep 300\"", "sleep 5 >/dev/null 2>&1", "echo \"$(date) sleep 300\"", "echo '$(sleep 300)'", "python -c 'import time; time.sleep(300)'", "for f in *.rs; do wc -l $f; done", "npm run check -- --all", "echo done; sleep 3",
        "git commit -F - <<'MSG'\nGuard\nsleep 300 is refused\nwhile true; do sleep 60; done\nMSG\ngit log -1", "cat <<EOF > f\nsleep 99\nEOF", ""] {
        assert!(!refused(cmd), "should pass: {cmd}");
    }
    // A here-document ends at its delimiter: what follows is read again.
    assert!(refused("cat <<EOF > f\nhello\nEOF\nsleep 300"));
    // The message says what to do instead.
    let why = refusal("sleep 300").unwrap();
    assert!(why.contains("end your turn") && why.contains("wakes you"), "{why}");
}

#[test]
fn the_hook_denies_with_claude_codes_answer_and_lets_through_what_it_cannot_read() {
    let bash = |c: &str| json!({ "hook_event_name": "PreToolUse", "tool_name": "Bash", "tool_input": { "command": c } });
    let d = decision(&bash("sleep 300")).expect("refused");
    assert_eq!(d.at("hookSpecificOutput").s("hookEventName"), "PreToolUse");
    assert_eq!(d.at("hookSpecificOutput").s("permissionDecision"), "deny");
    assert!(d.at("hookSpecificOutput").s("permissionDecisionReason").contains("end your turn"));
    assert_eq!(decision(&bash("sleep 5")), None);
    assert_eq!(decision(&json!({ "tool_name": "Read", "tool_input": { "file_path": "sleep 300" } })), None);
    assert_eq!(decision(&json!({})), None);
    assert_eq!(decision(&json!({ "tool_name": "Bash" })), None);
}

#[test]
fn a_claude_agent_is_started_with_the_guard_on_bash() {
    let w = world(); // a test world starts agents without their hooks: the launch settings are asked for here
    let h = sw::agents::adapter::Hook { shim: "/bin/board".into(), id: "repo/1".into(), role: "agent".into(), token: "t".into(), round: 0, dir: w.base.clone(), trusted: vec![] };
    let args = sw::agents::adapter::hook_args("claude", &h).unwrap().unwrap();
    let file = &args[args.iter().position(|a| a == "--settings").unwrap() + 1];
    let s: Value = serde_json::from_str(&std::fs::read_to_string(Path::new(file)).unwrap()).unwrap();
    let pre = s.at("hooks").arr("PreToolUse").to_vec();
    assert_eq!(pre.len(), 1, "{s}");
    assert!(pre[0].s("matcher").split('|').any(|m| m == "Bash"), "{s}");
    let hook = &pre[0].at("hooks")[0];
    assert!(hook.s("command").starts_with("'/bin/board' wait-guard --board "), "{hook}");
    assert!(!hook.b("async"), "only a hook that is waited for can refuse the call: {hook}");
    // Its turn-end hooks are as they were.
    assert!(s.at("hooks").at("Stop").is_array() && s.at("hooks").at("StopFailure").is_array());
}
