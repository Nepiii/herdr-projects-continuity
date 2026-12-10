//! The waits of one turn add up (agents/waited.rs): the program itself, as a Claude Code agent's hook runs it, refuses
//! the sleep that brings the turn past 30 seconds and starts from nothing at the next turn; without a turn or a task's
//! temporary folder it reads each command alone.
use crate::common;
use common::*;
use serde_json::{json, Value};
use std::io::Write;
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use sw::json::*;

/// A task's temporary folder, as the board gives it (temp.rs).
fn task_folder(w: &World) -> PathBuf {
    let d = w.base.join(format!("hp-{}", sw::agents::scratch::uid())).join("abc123").join("T-1");
    std::fs::create_dir_all(&d).unwrap();
    d
}
fn call(session: &str, turn: &str, cmd: &str) -> Value {
    json!({ "session_id": session, "prompt_id": turn, "hook_event_name": "PreToolUse", "tool_name": "Bash", "tool_input": { "command": cmd } })
}
fn start(tmp: Option<&Path>, input: &str) -> Child {
    let mut c = Command::new(env!("CARGO_BIN_EXE_herdr-projects"));
    c.arg("wait-guard").stdin(Stdio::piped()).stdout(Stdio::piped());
    match tmp { Some(d) => c.env("TMPDIR", d), None => c.env_remove("TMPDIR") };
    let mut child = c.spawn().unwrap();
    child.stdin.take().unwrap().write_all(input.as_bytes()).unwrap();
    child
}
/// What the hook answers: the reason of its refusal, or None when the call may run.
fn answer(child: Child) -> Option<String> {
    let o = child.wait_with_output().unwrap();
    assert!(o.status.success());
    let said = String::from_utf8(o.stdout).unwrap();
    if said.is_empty() { return None; }
    let d: Value = serde_json::from_str(&said).unwrap();
    assert_eq!(d.at("hookSpecificOutput").s("permissionDecision"), "deny");
    Some(d.at("hookSpecificOutput").t("permissionDecisionReason"))
}
fn hook(tmp: &Path, session: &str, turn: &str, cmd: &str) -> Option<String> { answer(start(Some(tmp), &call(session, turn, cmd).to_string())) }

/// TCK-0006: each under 30 seconds, 73 seconds in one turn.
#[test]
fn real_programs_sleeps_of_28_25_and_20_seconds_in_one_turn_are_refused_at_the_second() {
    let w = world();
    let d = task_folder(&w);
    assert_eq!(hook(&d, "s", "t1", "sleep 28"), None);
    let why = hook(&d, "s", "t1", "sleep 25").expect("the second is refused");
    assert!(why.ends_with(sw::agents::wait_guard::MESSAGE), "{why}");
    assert!(hook(&d, "s", "t1", "sleep 20").is_some(), "and so is the third");
}

#[test]
fn real_programs_the_same_sleeps_over_three_turns_pass() {
    let w = world();
    let d = task_folder(&w);
    for (turn, cmd) in [("t1", "sleep 28"), ("t2", "sleep 25"), ("t3", "sleep 20")] { assert_eq!(hook(&d, "s", turn, cmd), None, "{cmd}"); }
}

#[test]
fn real_programs_the_total_may_reach_30_seconds_and_a_refused_command_adds_nothing() {
    let w = world();
    let d = task_folder(&w);
    assert_eq!(hook(&d, "s", "t1", "sleep 28; git status"), None);
    assert!(hook(&d, "s", "t1", "sleep 25").is_some());
    assert!(hook(&d, "s", "t1", "sleep 31").is_some());
    assert_eq!(hook(&d, "s", "t1", "sleep 1.5"), None);
    assert_eq!(hook(&d, "s", "t1", "echo \"$(sleep 0.5)\""), None, "30 exactly");
    assert!(hook(&d, "s", "t1", "sleep 0.1").is_some(), "past 30");
    assert_eq!(hook(&d, "s", "t1", "git status"), None, "what does not wait still runs");
    // The sleeps of one command add up too, and no duration takes time off the total.
    assert!(hook(&d, "s", "t2", "sleep 20; sleep 20").is_some());
    assert_eq!(hook(&d, "s", "t2", "sleep 28"), None);
    for cmd in ["sleep -100", "sleep nans", "sleep 0"] { assert_eq!(hook(&d, "s", "t2", cmd), None, "{cmd}"); }
    assert!(hook(&d, "s", "t2", "sleep 5").is_some());
    // Nor does anything else the guard refuses today: a loop stays refused, whatever the total.
    assert!(hook(&d, "s", "t3", "while true; do sleep 1; done").unwrap().contains("polling"));
}

/// The task's agent and its reviewer have one temporary folder; the calls of a turn may run at the same moment.
#[test]
fn real_programs_each_conversation_has_its_own_total_and_calls_at_one_moment_are_all_counted() {
    let w = world();
    let d = task_folder(&w);
    assert_eq!(hook(&d, "agent", "t1", "sleep 28"), None);
    assert_eq!(hook(&d, "reviewer", "r1", "sleep 28"), None);
    assert!(hook(&d, "agent", "t1", "sleep 25").is_some());
    let input = call("agent", "t2", "sleep 10").to_string();
    let all: Vec<Child> = (0..8).map(|_| start(Some(&d), &input)).collect();
    assert_eq!(all.into_iter().filter_map(answer).count(), 5, "three of eight pass");
}

#[test]
fn real_programs_a_command_it_cannot_read_or_a_task_with_no_temporary_folder_blocks_nothing() {
    let w = world();
    let d = task_folder(&w);
    for _ in 0..3 {
        // Durations and input it cannot read.
        for cmd in ["sleep $n", "sleep ${n}s", "sleep soon", "echo 'sleep 25"] { assert_eq!(hook(&d, "s", "t1", cmd), None, "{cmd}"); }
        for input in ["", "not json", "{}", "[]"] { assert_eq!(answer(start(Some(&d), input)), None, "{input}"); }
        // No turn, no conversation, or no folder that is a task's: each command alone, as before.
        let input = call("s", "t1", "sleep 25; sleep 25");
        for gone in ["session_id", "prompt_id"] {
            let mut i = input.clone();
            i.as_object_mut().unwrap().remove(gone);
            assert_eq!(answer(start(Some(&d), &i.to_string())), None, "no {gone}");
        }
        for tmp in [None, Some(d.join("not-there"))] { assert_eq!(answer(start(tmp.as_deref(), &input.to_string())), None, "{tmp:?}"); }
    }
    // Totals cut off in the middle start over; a file it cannot read or write is left alone.
    std::fs::write(d.join("wait-guard.json"), "{\"s/t8\": 28").unwrap();
    assert_eq!(hook(&d, "s", "t8", "sleep 25"), None);
    assert!(hook(&d, "s", "t8", "sleep 25").is_some());
    std::fs::remove_file(d.join("wait-guard.json")).unwrap();
    std::fs::create_dir_all(d.join("wait-guard.json")).unwrap();
    for _ in 0..3 { assert_eq!(hook(&d, "s", "t9", "sleep 25"), None); }
    assert!(hook(&d, "s", "t9", "sleep 31").is_some(), "one long wait is refused all the same");
}

#[test]
fn real_programs_fractions_of_a_millisecond_are_counted_exactly() {
    let w = world();
    let d = task_folder(&w);
    assert_eq!(hook(&d, "s", "t1", "sleep 30"), None);
    assert!(hook(&d, "s", "t1", "sleep 0.0004").is_some(), "past 30");
    assert_eq!(hook(&d, "s", "t2", "sleep 29.9995"), None);
    assert_eq!(hook(&d, "s", "t2", "sleep 0.0005"), None, "30 exactly");
    for _ in 0..3 { assert_eq!(hook(&d, "s", "t3", "sleep 9.9999"), None); }
    assert!(hook(&d, "s", "t3", "sleep 0.0004").is_some(), "29.9997 and 0.0004");
}

/// A sleep the shell surely skips adds nothing, nor one of a command it cannot read; one that may run does (what
/// `test -d x` answers is known only once it has run), the longest way through an `if` or a `case`.
#[test]
fn real_programs_a_sleep_the_shell_surely_skips_adds_nothing() {
    let w = world();
    let d = task_folder(&w);
    for (n, cmd) in ["true || sleep 20", "true ||\nsleep 20", "true || # no\n\nsleep 20", ": || sleep 20", "sleep 0 || sleep 20", "false && sleep 20", "false &&\nsleep 20", "false && true && sleep 20", "! true && sleep 20", "! false || sleep 20", "(false) && sleep 20", "{ false; } && sleep 20",
        "true || { date; sleep 20; }", "true || (date; sleep 20)", "true || echo \"$(sleep 20)\"", "true || echo $(date; sleep 20)", "true || date | sleep 20", "false && date || true || sleep 20", "date && false && sleep 20", "date || true || sleep 20",
        "if false; then sleep 20; fi", "if true; then date; else date; sleep 20; fi", "if false; then echo \"$(sleep 20)\"; fi", "if false; then date; elif false; then sleep 20; fi",
        "f() { date; sleep 20; }", "function f { date; sleep 20; }", "function f() { sleep 20; }", "exit 0; sleep 20", "{ exit 0; }; sleep 20", "exec date; sleep 20", "if true; then exit; fi; sleep 20", "(exit 0; sleep 20)",
        "case x in\nsleep) date;;\nesac", "false &>/dev/null && sleep 20", "exit 3; sleep 20", "echo \"$(date)\" \"$(exit 0; sleep 20)\"", "! { date; true; } && sleep 20", "! { date; false; } || sleep 20", "{ true; } || sleep 20", "sleep 20; echo 'x", "sleep 20; echo \"x", "sleep 20; echo $(date", "sleep 20; if true", "sleep 20 )"].iter().enumerate() {
        let turn = format!("a{n}");
        assert_eq!(hook(&d, "s", &turn, "sleep 20"), None);
        assert_eq!(hook(&d, "s", &turn, cmd), None, "does not wait: {cmd}");
        assert_eq!(hook(&d, "s", &turn, "sleep 10"), None, "took nothing: {cmd}");
    }
    for (n, cmd) in ["cd x && sleep 20", "true && sleep 20", "false || sleep 20", "true || date; sleep 20", "true || date && sleep 20", "gh pr view || true\nsleep 20", "date | cat; sleep 20", "date & sleep 20", "date && sleep 20 || true",
        "if true; then sleep 20; fi", "if false; then date; else sleep 20; fi", "if false; then date; elif true; then sleep 20; fi", "if true; then echo \"$(sleep 20)\"; fi", "test -d /dev/null || sleep 20", "test -d / && sleep 20", "test -d /dev/null && true || sleep 20", "false && date || sleep 20", "true && ! true || sleep 20",
        "if sleep 20; then date; fi", "if true; then date; fi; sleep 20", "case x in x) sleep 20;; esac", "case x in (x) date; sleep 20;; esac", "case x in x) date\n\nsleep 20;; esac", "case x in y) date;; esac; sleep 20", "case x in exit) date;; esac; sleep 20",
        "f() { date; }; sleep 20", "f() { sleep 20; }; f", "f() { sleep 10; }; f; f", "function f { sleep 20; }; date; f", "f() { return; }; sleep 20", "(exit 0); sleep 20", "cd / || exit 1; sleep 20", "if false; then exit; fi; sleep 20", "test -d /dev/null && exit; sleep 20", "while false; do exit; done; sleep 20", "if test -d /dev/null; then exit; fi; sleep 20",
        "exit 0 | date; sleep 20", "{ exit 0; } | date; sleep 20", "exit 0 & sleep 20", "{ exit; } & sleep 20", "{ date; sleep 20; }", "(date; sleep 20)", "x=$(sleep 20)", "echo `date; sleep 20`", "echo \"$(date; sleep 20)\"", "echo $(false) && sleep 20", "cat <(false) && sleep 20", "a=(false) && sleep 20", "set -o pipefail; false | true || sleep 20", "exec >/dev/null; sleep 20", "if true >/dev/null/no-file; then :; else sleep 20; fi", "true >/dev/null/no-file || sleep 20", "true 2>&1 >/dev/null/no-file || sleep 20", "{ true; } >/dev/null/no-file || sleep 20", "(true) >/dev/null/no-file || sleep 20", "date; (true) >/dev/null/no-file || sleep 20", "exit 0 >/dev/null/no-file; sleep 20", "true || (date) >/dev/null/no-file; sleep 20", "! false >/dev/null/no-file && sleep 20", "{ exit; } </dev/null/no-file; sleep 20", "if true; then exit; fi </dev/null/no-file; sleep 20", "(true) </dev/null/no-file | date || sleep 20", "sleep 0 </dev/null/no-file || sleep 20", "cat <<EOF\nx\nEOF\nsleep 20", "date &>/dev/null; sleep 20", "true &>/dev/null/no-file || sleep 20", "true &>>/dev/null/no-file || sleep 20", "true&>/dev/null/no-file || sleep 20", "if true &>/dev/null/no-file; then :; else sleep 20; fi", "exit 0 &>/dev/null/no-file; sleep 20", "sleep 0 &>/dev/null/no-file || sleep 20", "{ true; } &>/dev/null/no-file || sleep 20", "(: ${x:?}) || sleep 20", "(true \"${x:?}\") || sleep 20", "(readonly a=1; a=2 true) || sleep 20", "(readonly a=1; a=2; true) || sleep 20", "readonly a=1; a=2 true || sleep 20", "return; sleep 20", "exit 1 2; sleep 20", "sleep 20 &>/dev/null", "date &>/dev/null && sleep 20",
        "! { printf 'ready\\n'; true; } || sleep 20", "! { printf 'checking\\n'; false; } && sleep 20", "! { date; { true; }; } || sleep 20", "! (date; false) && sleep 20", "! if true; then date; fi || sleep 20", "! if true; then date; else sleep 20; fi; ! if true; then sleep 20; fi", "if ! { date; true; }; then date; else sleep 20; fi", "if ! { date; false; }; then sleep 20; fi", "if false & then sleep 20; fi", "if false; >/dev/null; then sleep 20; fi", "if false; f() { date; }; then sleep 20; fi", "if true; ! ; then date; else sleep 20; fi", "exit 0 && date & sleep 20", "if false; <<EOF\nEOF\nthen sleep 20; fi", "f() { sleep 20; }; false && f() { date; }; f", "g() { f; }; f() { sleep 20; }; g", "true() { false; }; true || sleep 20", "exit() { date; }; exit; sleep 20", "sleep 20 && (>/dev/null)", "false &&\n>/dev/null\nsleep 20", "printf '%s %s\\n' \"$(date; exit 0; :)\" \"$(sleep 20)\"", "echo \"$(exit 0; :)$(sleep 20)\"", "echo \"`exit 0; :` `sleep 20`\"", "echo \"$(exit; :)\" $(sleep 20)", "echo $(exit 0; :) $(sleep 20)", "echo `exit 0; :` `sleep 20`", "echo \"$(true || date)\" \"$(false; sleep 20)\"", "echo \"$(f() { exit; }; exit; :)\" \"$(date \"$(exit; :)\" \"$(sleep 20)\")\"", "x=\"$(exit 0; :)\" y=\"$(sleep 20)\"", "echo \"$(exit 0; :)\"; sleep 20", "echo \"$(sleep 10; exit; :)\" \"$(sleep 10)\"", "cat <(exit 0; :) <(sleep 20)",
        "if false; then date; date; else date & sleep 20; fi", "case x in y) exit 0; date;; x) date & sleep 20;; esac", "if false; then date; elif date & then sleep 20; fi", "coproc { date; exit; }; sleep 20", "select x in a; do exit; done </dev/null; sleep 20"].iter().enumerate() {
        let turn = format!("b{n}");
        assert_eq!(hook(&d, "s", &turn, "sleep 20"), None);
        assert!(hook(&d, "s", &turn, cmd).is_some(), "waits: {cmd}");
    }
    // One way through an `if` or a `case` runs, not all of them.
    for (n, cmd) in ["if date; then sleep 15; else sleep 10; fi", "if date; then sleep 5; elif date; then sleep 15; else echo \"$(sleep 15)\"; fi", "case $x in a) sleep 15;; *) sleep 15;; esac"].iter().enumerate() {
        let turn = format!("c{n}");
        assert_eq!(hook(&d, "s", &turn, "sleep 15"), None);
        assert_eq!(hook(&d, "s", &turn, cmd), None, "15 seconds: {cmd}");
        assert!(hook(&d, "s", &turn, "sleep 1").is_some(), "all 15 were counted: {cmd}");
    }
    // A branch that goes on into the next one (Bash 3.2, a Mac's, does not take it).
    assert_eq!(sw::agents::waits::waits("case x in x) sleep 5;& z) sleep 20;; *) sleep 7;; esac"), 25.0);
}
