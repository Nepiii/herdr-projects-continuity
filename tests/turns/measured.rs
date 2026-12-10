//! The measured wait of a turn (agents/measured.rs): past 13 and a half minutes of commands that use no processor, or 30 minutes of
//! commands in all, the hook refuses the next one with exit code 2, however the wait was written.
use crate::common;
use common::*;
use serde_json::{json, Value};
use std::io::Write;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use sw::json::*;

use super::measured_way_out::{NO_WAY_OUT, WAYS_OUT};
const REFUSED: &str = "plafond d'attente du tour atteint : termine ton tour et rapporte";
/// The three forms the text filter of PRJ-22 does not see.
const FORMS: [&str; 3] = ["runner=; exec $runner; sleep 20", "sleep -- 31", "echo ok >\"$(sleep 31; echo /dev/null)\""];

pub(super) fn task_folder(w: &World) -> PathBuf {
    let d = w.base.join(format!("hp-{}", sw::agents::scratch::uid())).join("abc123").join("T-1");
    std::fs::create_dir_all(&d).unwrap();
    d
}
pub(super) fn call(event: &str, turn: &str, id: &str, cmd: &str) -> Value {
    json!({ "session_id": "s", "prompt_id": turn, "hook_event_name": event, "tool_name": "Bash", "tool_use_id": id, "tool_input": { "command": cmd } })
}
/// A turn that took `total`, of it `wait` in waits (nanoseconds), as the file keeps it.
pub(super) fn turn_of(turn: &str, wait: i64, total: i64) -> Value {
    json!({ "turn": turn, "starts": {}, "spans": [{ "from": 0, "to": total, "used": 0, "worth": total }], "waits": [{ "from": 0, "to": total, "used": 0, "worth": wait }] })
}
/// What the program does with a hook's input: its exit code, what it prints, and its errors.
pub(super) fn run(tmp: Option<&Path>, input: &str) -> (i32, String, String) {
    let mut c = Command::new(env!("CARGO_BIN_EXE_herdr-projects"));
    c.args(["wait-guard", "--report", "/x/bin/herdr-projects"]).stdin(Stdio::piped()).stdout(Stdio::piped()).stderr(Stdio::piped());
    match tmp { Some(d) => c.env("TMPDIR", d), None => c.env_remove("TMPDIR") };
    let mut child = c.spawn().unwrap();
    child.stdin.take().unwrap().write_all(input.as_bytes()).unwrap();
    let o = child.wait_with_output().unwrap();
    (o.status.code().unwrap(), String::from_utf8(o.stdout).unwrap(), String::from_utf8(o.stderr).unwrap())
}

#[test]
fn real_programs_past_the_cap_the_next_command_is_refused_with_code_2_whatever_its_form() {
    let w = world();
    let d = task_folder(&w);
    let seed = |turn: &str, wait: i64, total: i64| std::fs::write(d.join("wait-measured.json"), json!({ "s": turn_of(turn, wait, total) }).to_string()).unwrap();
    for (wait, total) in [(810_000_000_001i64, 810_000_000_001i64), (0, 1_800_000_000_001)] {
        seed("t1", wait, total);
        for cmd in FORMS.iter().chain(&["npm run check"]) {
            let (code, out, err) = run(Some(&d), &call("PreToolUse", "t1", "a", cmd).to_string());
            assert_eq!((code, out.as_str(), err.trim()), (2, "", REFUSED), "{cmd}");
        }
        // A way out of the turn still runs: the report, a commit, git's reads; nothing may hide behind them.
        for cmd in WAYS_OUT { assert_eq!(run(Some(&d), &call("PreToolUse", "t1", "a", cmd).to_string()).0, 0, "{cmd}"); }
        // Refused by the cap (code 2), or before it by the text filter (its deny).
        for cmd in NO_WAY_OUT { let (code, out, _) = run(Some(&d), &call("PreToolUse", "t1", "a", cmd).to_string()); assert!(code == 2 || out.contains("\"deny\""), "{cmd}"); }
        assert_eq!(run(Some(&d), &call("PreToolUse", "t2", "a", "npm run check").to_string()).0, 0, "a new turn");
    }
    // Exactly at the caps, the command runs.
    seed("t1", 810_000_000_000, 1_800_000_000_000);
    assert_eq!(run(Some(&d), &call("PreToolUse", "t1", "a", "npm run check").to_string()).0, 0);
}

/// What cannot be read or has no place to be kept refuses nothing, whatever the total was.
#[test]
fn real_programs_no_folder_an_unreadable_input_or_a_damaged_file_block_nothing() {
    let w = world();
    let d = task_folder(&w);
    let pre = call("PreToolUse", "t1", "a", "npm run check").to_string(); // refused past the cap when the file is sound
    for cut in ["", "{\"s\": {\"tu", "[1, 2]", "{\"s\": 4}"] {
        std::fs::write(d.join("wait-measured.json"), cut).unwrap();
        assert_eq!(run(Some(&d), &pre), (0, String::new(), String::new()), "{cut}");
    }
    let over = json!({ "s": turn_of("t1", 900_000_000_000, 900_000_000_000) }).to_string();
    let spoiled = w.base.join("not-a-task"); std::fs::create_dir_all(&spoiled).unwrap();
    for tmp in [None, Some(spoiled.as_path())] { assert_eq!(run(tmp, &pre).0, 0, "no task folder"); }
    for input in ["", "{", "[]", "{\"tool_name\": \"Bash\"}", "{\"tool_name\": \"Bash\", \"session_id\": \"s\", \"hook_event_name\": \"PostToolUse\", \"prompt_id\": 4}"] {
        std::fs::write(d.join("wait-measured.json"), &over).unwrap();
        assert_eq!(run(Some(&d), input).0, 0, "{input}");
    }
    std::fs::write(d.join("wait-measured.json"), &over).unwrap();
    assert_eq!(run(Some(&d), &call("PostToolUse", "t1", "a", "git status").to_string()).0, 0, "an end never refuses");
    // A turn past the cap, each time with one thing that cannot be.
    let big = 900_000_000_000i64;
    let span = |from: i64, to: i64, worth: i64| json!({ "from": from, "to": to, "used": 0, "worth": worth });
    let far = i64::MAX - 1;
    for (key, bad) in [
        ("starts", json!(3)), ("starts", json!({ "a": 1 })), ("starts", json!({ "a": { "at": "x" } })), ("starts", json!({ "a": { "at": far } })), ("starts", Value::Null),
        ("spans", json!("x")), ("spans", json!([4])), ("spans", json!([{ "from": 1, "to": "x", "used": 0, "worth": 0 }])), ("spans", json!([])), ("spans", Value::Null),
        ("spans", json!([span(big, 0, big)])), ("spans", json!([span(0, big, big - 1)])), ("spans", json!([span(0, big, big), span(0, big, big)])), ("spans", json!([span(far - big, far, big)])), ("spans", json!([span(-1, big, big + 1)])),
        ("waits", json!("inf")), ("waits", json!([span(5, 1, big)])), ("waits", json!([span(0, 5, big)])), ("waits", json!([span(0, big, -1), span(0, big, big)])), ("waits", json!([span(0, big, big), span(big - 5, big, 5)])), ("waits", json!([span(0, big + 1, big)])), ("waits", json!([{ "from": 0, "to": big, "used": 0, "worth": 1e30 }])), ("waits", Value::Null),
    ] {
        let mut t = turn_of("t1", big, big); t[key] = bad.clone();
        std::fs::write(d.join("wait-measured.json"), json!({ "s": t }).to_string()).unwrap();
        assert_eq!(run(Some(&d), &pre), (0, String::new(), String::new()), "{key} {bad}");
    }
    for scalars in [json!({ "turn": "t1", "wait": "inf", "total": 0 }), json!({ "turn": "t1", "wait": big, "total": big })] {
        std::fs::write(d.join("wait-measured.json"), json!({ "s": scalars }).to_string()).unwrap();
        assert_eq!(run(Some(&d), &pre).0, 0, "{scalars}");
    }
    std::fs::write(d.join("wait-measured.json"), &over).unwrap();
    for unread in [Value::Null, json!({}), json!({ "command": null }), json!({ "command": 4 }), json!("x")] {
        let mut c = call("PreToolUse", "t1", "a", ""); c["tool_input"] = unread.clone();
        assert_eq!(run(Some(&d), &c.to_string()).0, 0, "{unread}");
    }
    let mut none = call("PreToolUse", "t1", "a", "npm run check"); none["prompt_id"] = Value::Null;
    assert_eq!(run(Some(&d), &none.to_string()).0, 0, "no turn");
}

use sw::agents::measured::{end, start, Moment};
pub(super) const S: i64 = 1_000_000_000;
pub(super) fn at(s: i64, used: i64) -> Moment { Moment { at: s * S, agent: Some((7, used * S)) } }
fn pre(o: &mut Obj, turn: &str, id: &str, cmd: &str, m: Moment) -> bool { start(o, &call("PreToolUse", turn, id, cmd), m, "").is_none() }
fn post(o: &mut Obj, turn: &str, id: &str, m: Moment) { end(o, &call("PostToolUse", turn, id, ""), m) }
fn wait(o: &Obj) -> (i64, i64) {
    let sum = |k: &str| o.at("s").arr(k).iter().map(|s| s.i("worth")).sum::<i64>() / S;
    (sum("waits"), sum("spans"))
}

#[test]
fn each_form_repeated_past_the_cap_is_refused_at_the_next_command() {
    for (cmd, secs) in FORMS.iter().zip([20, 31, 31]) {
        let (mut o, mut t, mut n) = (Obj::new(), 0, 0);
        while pre(&mut o, "t1", &n.to_string(), cmd, at(t, 0)) { t += secs; post(&mut o, "t1", &n.to_string(), at(t, 0)); n += 1; }
        assert_eq!(n, 810 / secs + 1, "{cmd}: refused at the first command after 810 seconds");
        assert!(pre(&mut o, "t2", "x", cmd, at(t, 0)), "the next turn starts from nothing");
        assert_eq!(wait(&o), (0, 0));
    }
}

#[test]
fn work_is_no_wait_but_counts_in_the_whole() {
    let mut o = Obj::new();
    for n in 0..9 {
        assert!(pre(&mut o, "t1", "a", "npm run check", at(n * 200, n * 300)));
        post(&mut o, "t1", "a", at(n * 200 + 200, n * 300 + 300));
    }
    assert_eq!(wait(&o), (0, 1800));
    assert!(pre(&mut o, "t1", "a", "npm run check", at(1800, 2700)), "30 minutes exactly");
    post(&mut o, "t1", "a", at(1801, 2702));
    assert!(!pre(&mut o, "t1", "b", "npm run check", at(1801, 2702)));
}

/// Commands that run at one moment count once, and a command that never ended, and an end that matches no start,
/// add nothing; where Claude Code gives its own duration, that one counts.
#[test]
fn what_did_not_wait_adds_nothing() {
    let mut o = Obj::new();
    for id in ["a", "b"] { pre(&mut o, "t1", id, "sleep 20", at(0, 0)); }
    for id in ["a", "b"] { post(&mut o, "t1", id, at(20, 0)); }
    assert_eq!(wait(&o), (20, 20), "at one moment");
    pre(&mut o, "t1", "lost", "x", at(20, 0)); // stopped: no end
    pre(&mut o, "t1", "c", "x", at(500, 0));
    post(&mut o, "t1", "c", at(501, 0));
    assert_eq!(wait(&o), (21, 21), "no end");
    pre(&mut o, "t1", "d", "x", at(600, 0));
    let mut asked = call("PostToolUseFailure", "t1", "d", ""); asked["duration_ms"] = json!(2000);
    end(&mut o, &asked, at(900, 0));
    assert_eq!(wait(&o), (23, 23), "its own duration");
    pre(&mut o, "t1", "e", "x", at(900, 0));
    end(&mut o, &call("PostToolUse", "t1", "e", ""), Moment { at: 950 * S, agent: None });
    assert_eq!(wait(&o), (23, 73), "no processor time known");
    pre(&mut o, "t1", "f", "x", at(950, 0));
    post(&mut o, "t2", "f", at(990, 0));
    post(&mut o, "t1", "unknown", at(990, 0));
    assert_eq!(wait(&o), (23, 73), "another turn's end, an end with no start");
    post(&mut o, "t1", "f", at(10, 0));
    assert_eq!(wait(&o), (23, 73), "a clock that went back");
}

/// A short command that runs wholly during a long one takes nothing from it, and the long one's work is work.
#[test]
fn a_short_command_inside_a_long_one_takes_nothing_from_it() {
    let mut o = Obj::new();
    pre(&mut o, "t1", "long", "sleep 100", at(0, 0));
    pre(&mut o, "t1", "short", "sleep 10", at(40, 0));
    post(&mut o, "t1", "short", at(50, 0));
    post(&mut o, "t1", "long", at(100, 0));
    assert_eq!(wait(&o), (100, 100), "once, and whole");
    pre(&mut o, "t1", "x", "npm run check", at(200, 0));
    for (id, from) in [("y", 210), ("z", 250)] { pre(&mut o, "t1", id, "sleep 10", at(from, 0)); post(&mut o, "t1", id, at(from + 10, 0)); }
    post(&mut o, "t1", "x", at(300, 150));
    assert_eq!(wait(&o), (100, 200), "the check's processor time is known at its end");
    pre(&mut o, "t1", "left", "npm run check", at(400, 200));
    pre(&mut o, "t1", "in", "sleep 10", at(410, 200));
    post(&mut o, "t1", "in", at(420, 200));
    let mut sent = call("PostToolUse", "t1", "left", ""); sent["tool_response"] = json!({ "backgroundTaskId": "b1" });
    end(&mut o, &sent, at(500, 200));
    assert_eq!(wait(&o), (110, 300), "sent to the background: only what waited inside it");
}

/// The kernel's own answer: a child that computed is counted once it ended, one that slept is not, in each form.
#[test]
fn real_programs_the_processor_time_of_ended_children_is_read() {
    use std::io::BufRead;
    let mut sh = Command::new("/bin/bash").stdin(Stdio::piped()).stdout(Stdio::piped()).spawn().unwrap();
    let mut lines = std::io::BufReader::new(sh.stdout.take().unwrap());
    let mut input = sh.stdin.take().unwrap();
    let pid = sh.id() as i32;
    let mut used = |cmd: &str| {
        let before = sw::agents::spent::spent(pid).unwrap().children;
        writeln!(input, "bash -c {} >/dev/null; echo end", sw::util::shq(cmd)).unwrap();
        lines.read_line(&mut String::new()).unwrap();
        sw::agents::spent::spent(pid).unwrap().children - before
    };
    let work = used("i=0; while [ $i -lt 300000 ]; do i=$((i+1)); done");
    for form in FORMS {
        let short = form.replace("20", "0.5").replace("31", "0.5");
        let slept = used(&short);
        assert!(slept < 400_000_000 && slept < work, "{short}: {slept} against {work}");
    }
    drop(input);
    sh.wait().unwrap();
    assert!(work > 100_000_000, "{work}");
}

/// A command its timeout sent to the background still computes, and the kernel has not added its time yet: no wait.
#[test]
fn a_command_sent_to_the_background_adds_no_wait() {
    let mut o = Obj::new();
    pre(&mut o, "t1", "a", "npm run check", at(0, 0));
    let mut sent = call("PostToolUse", "t1", "a", ""); sent["tool_response"] = json!({ "backgroundTaskId": "b1", "timedOutAfterMs": 811000 });
    end(&mut o, &sent, at(811, 0));
    assert_eq!(wait(&o), (0, 811));
    assert!(pre(&mut o, "t1", "b", "git status", at(811, 0)));
}

/// A machine up for 400 days: nanoseconds past what a float holds are still exact.
#[test]
fn a_long_uptime_changes_nothing() {
    let day = 86_400 * S;
    let mut o = Obj::new();
    let mut t = 400 * day + 1;
    for n in 0..41 {
        assert!(start(&mut o, &call("PreToolUse", "t1", "a", "x"), Moment { at: t, agent: Some((7, 1)) }, "").is_none(), "{n}");
        t += 20 * S + 3;
        end(&mut o, &call("PostToolUse", "t1", "a", ""), Moment { at: t, agent: Some((7, 1)) });
        t += 7;
    }
    assert_eq!(o.at("s").arr("waits").len(), 41);
    assert!(start(&mut o, &call("PreToolUse", "t1", "a", "x"), Moment { at: t, agent: Some((7, 1)) }, "").is_some());
}
