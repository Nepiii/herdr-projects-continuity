//! Who speaks to a task: only the human's own gesture (a key of the board, a command in their terminal) starts a task's
//! counts again and gives a limit once more. A session of an agent never does, in a pane or not, nor a text typed in a
//! task's pane: it starts the turn, and the counts stay.
use crate::common;
use common::pilot::{in_pane, ok};
use common::*;
use serde_json::{json, Value};
use sw::json::*;

fn major(id: &str) -> Value { json!({ "verdict": { "meets": true, "text": "Looked at it.", "findings": [{ "id": id, "severity": "major", "subject": "Wrong number", "where": "f.txt", "proof": "ran it" }] } }) }
fn work(n: i64) -> Value { json!({ "files": { "f.txt": format!("{n}\n") }, "commit": format!("v{n}"), "note": format!("Did v{n}.") }) }
fn settled(id: &str, want: &str) -> Obj { let mut t = settle(id); for _ in 0..4 { if t.s("stage") != want { t = settle(id); } } t }
/// The quiet time after a message passes (`review.afterChat`), then the task is reviewed.
fn quiet(w: &World, id: &str) -> Obj { settle(id); sw::clock::advance(61_000); sw::housekeeping::housekeeping(&w.socket, sw::housekeeping::Force::Yes); settled(id, "approval") }
/// What follows runs in a shell that a program's Bash tool started (`marker` is what it sets), or, "", in the human's.
fn marked(marker: &str) { for k in ["CLAUDECODE", "AI_AGENT", "CODEX_THREAD_ID"] { unsafe { std::env::remove_var(k) } } if !marker.is_empty() { unsafe { std::env::set_var(marker, "1") } } }
/// Who typed each text for the task's agent, as said-by.jsonl has it, the board's own left out.
fn said_by(id: &str) -> Vec<String> { sw::store::files::read_lines(&sw::store::files::dir_of(id).join("said-by.jsonl")).iter().map(|e| e.t("by")).filter(|b| b != "board").collect() }

/// The messages of TCK-2053 (controle-prefacturation/61, its said-by.jsonl without the words): the first 15, in 3 runs
/// between the board's own, that the QA session, a Claude outside any herdr pane, sent with `ws-tell`, all noted as "you".
#[test]
fn tck_2053_a_qa_sessions_messages_after_each_limit_never_start_the_review_rounds_again() {
    let w = world_with(Opts { repo: true, settings: json!({ "review.rounds": 2, "review.total": 50 }), ..Default::default() });
    w.script(json!({ "worker": (1..=60).map(work).collect::<Vec<_>>(), "reviewer": (0..30).map(|n| major(if n == 0 { "" } else { "F1" })).collect::<Vec<_>>() }));
    let id = w.add("TCK-2053");
    delegate(&id);
    let t = settled(&id, "approval");
    let mut sent = 3;
    assert_eq!((t.s("stage"), t.i("reviewRounds"), prompts(&w, t.at("link").s("pane")).len()), ("approval", 2, sent), "{}", t.at("failure"));
    sw::clock::set(Some(sw::clock::now()));
    marked("CLAUDECODE");
    for (n, run) in [9, 4, 2].into_iter().enumerate() {
        for m in 1..=run { ok(&["tell", &id, &format!("┌─ MESSAGE D UNE AUTRE SESSION ──\n│ De : QA /nouveau-ticket\nÉcart {n}.{m}.")]); settle(&id); sw::clock::advance(1_000); }
        sent += run;
        let t = quiet(&w, &id);
        assert_eq!((t.s("stage"), t.i("reviewRounds"), prompts(&w, t.at("link").s("pane")).len()), ("approval", 2, sent), "run {n}: one turn a message, and it stops at the count: {}", t.at("failure"));
        assert!(t.at("review").at("pass") == &json!(false), "{}", t.at("review"));
    }
    marked("");
    assert!(said_by(&id).len() == 30 && said_by(&id).iter().all(|b| b == "session"), "{:?}", said_by(&id));
}

const COUNTS: [&str; 4] = ["checkFails", "reviewRounds", "prRounds", "syncRepairs"];
/// Every count at 3, stopped at its tokens; or, `stage` "failed", something to retry.
fn at_its_limits(id: &str, stage: &str) {
    sw::store::tasks::reopen(id, |t| {
        for k in COUNTS { t.put(k, 3); }
        t.put("stage", stage); t.put("spent", json!({ "total": 900, "base": 0 })); t.put("autoRounds", json!({ "n": 6, "why": ["review"] }));
        t.put("limitStop", if stage == "stopped" { json!({ "what": "tokens", "limit": "500", "role": "agent", "used": 900 }) } else { Value::Null });
        t.put("failure", if stage == "failed" { json!({ "stage": "check", "title": "The check failed", "detail": "boom" }) } else { Value::Null });
        Ok(sw::store::tasks::Change::Write)
    }).unwrap();
}
fn counts(id: &str) -> (Vec<i64>, i64, i64) { let t = task(id); (COUNTS.iter().map(|k| t.i(k)).collect(), t.at("spent").i("base"), sw::finish::rounds::spent(&t)) }
fn kept() -> (Vec<i64>, i64, i64) { (vec![3; 4], 0, 6) }
fn yours() -> (Vec<i64>, i64, i64) { (vec![0; 4], 900, 6) }
fn at_work(w: &World) -> String {
    w.script(json!({ "worker": (0..40).map(|_| json!({ "status": "working" })).collect::<Vec<_>>() }));
    let id = w.add("Counts");
    delegate(&id); settle(&id);
    id
}
fn prompted(w: &World, id: &str) -> usize { prompts(w, task(id).at("link").s("pane")).len() }

#[test]
fn a_message_of_yours_starts_the_counts_and_the_limit_again_a_sessions_only_starts_the_turn() {
    let w = world();
    let id = at_work(&w);
    // a session: Claude Code or Codex outside any pane, a service with no terminal, the task's own agent's pane
    let pane = task(&id).at("link").t("pane");
    let afar = |by: &str| { let mut req = json!({ "action": "tell", "id": id, "text": "Go on." }); if !by.is_empty() { req["by"] = json!(by); } assert!(sw::remote::door("do", &req).unwrap().b("ok")); };
    let cases: Vec<(&str, Box<dyn Fn()>)> = vec![
        ("CLAUDECODE", Box::new(|| { marked("CLAUDECODE"); ok(&["tell", &id, "Go on."]); })),
        ("CODEX_THREAD_ID", Box::new(|| { marked("CODEX_THREAD_ID"); ok(&["tell", &id, "Go on."]); })),
        ("no terminal", Box::new(|| { sw::who_speaks::set_terminal(Some(false)); ok(&["tell", &id, "Go on."]); })),
        ("a task's pane", Box::new(|| { in_pane(&w, &pane); ok(&["tell", &id, "Go on."]); })),
        ("another machine that does not say", Box::new(|| afar(""))),
        ("another machine's session", Box::new(|| afar("session"))),
    ];
    for (n, (what, send)) in cases.iter().enumerate() {
        at_its_limits(&id, "working");
        let before = prompted(&w, &id);
        send();
        marked(""); sw::who_speaks::set_terminal(Some(true)); in_pane(&w, "");
        assert_eq!((counts(&id), task(&id).s("stage"), task(&id).at("limitStop").is_null()), (kept(), "working", true), "{what}");
        assert_eq!(prompted(&w, &id), before + 1, "{what}: the turn is started");
        assert_eq!(said_by(&id).len(), 2 * (n + 1));
    }
    assert!(said_by(&id).iter().all(|b| b == "session"), "{:?}", said_by(&id));
    // you: your terminal, the board's box (whatever started the board), your board on another machine
    let key = || { marked("CLAUDECODE"); sw::who_speaks::set_terminal(Some(false)); let d = sw::board::job::run(sw::board::job::Job::Tell { id: id.clone(), text: "Go on.".into(), fresh: false, quote: true }); assert!(d.ok); marked(""); sw::who_speaks::set_terminal(Some(true)); };
    let yours_of: Vec<(&str, Box<dyn Fn()>)> = vec![("terminal", Box::new(|| { ok(&["tell", &id, "Go on."]); })), ("board", Box::new(key)), ("another machine's board", Box::new(|| afar("you")))];
    let n = said_by(&id).len();
    for (what, send) in &yours_of { at_its_limits(&id, "stopped"); send(); assert_eq!(counts(&id), yours(), "{what}"); }
    assert!(said_by(&id)[n..].iter().all(|b| b == "you"), "{:?}", said_by(&id));
}

#[test]
fn a_message_of_a_coordinator_or_of_its_autopilot_changes_no_count() {
    use common::pilot::*;
    let w = pilot_world();
    let co = proj(&w);
    w.script(json!({ "coordinator": [{ "status": "working" }, { "status": "working" }], "worker": (0..9).map(|_| json!({ "status": "working" })).collect::<Vec<_>>() }));
    ok(&["autopilot", "on", "--project", "proj", "--goal", "Docs", "--autopilot.every", "none", "--autopilot.startAtOnce", "no"]);
    tick(&w);
    in_pane(&w, &pane_of(&co));
    assert!(sw::autopilot::turn::autopilot_turn(&co));
    ok(&["add", "Counts", "--repo", "proj"]);
    let id = sw::store::tasks::list(Default::default()).into_iter().find(|t| t.s("title") == "Counts").unwrap().t("id");
    ok(&["delegate", &id]); settle(&id);
    // its wake's turn (it may only answer a question), then a turn of its own, with your words passed on
    at_its_limits(&id, "asks");
    sw::store::tasks::set(&id, json!({ "kind": "question", "msg": "Which one?" })).unwrap();
    ok(&["tell", &id, "Go on."]);
    assert_eq!((counts(&id), task(&id).s("stage")), (kept(), "working"));
    end_turn(&w, &co); tick(&w); busy(&w, &co);
    assert!(!sw::autopilot::turn::autopilot_turn(&co));
    at_its_limits(&id, "working");
    ok(&["tell", &id, "Jean says go on."]);
    assert_eq!((counts(&id), task(&id).s("stage")), (kept(), "working"));
    at_its_limits(&id, "failed");
    ok(&["retry", &id]);
    assert_eq!(counts(&id), kept());
    in_pane(&w, "");
    assert!(said_by(&id).iter().all(|b| b == "coordinator"), "{:?}", said_by(&id));
}

#[test]
fn retry_approve_anyway_and_a_new_delegation_of_a_session_leave_review_total() {
    let w = world();
    let id = to_approval(&w, "Commands");
    for (cmd, stage) in [(vec!["retry", id.as_str()], "failed"), (vec!["approve", id.as_str(), "--anyway"], "approval"), (vec!["delegate", id.as_str()], "failed")] {
        for (marker, want) in [("CLAUDECODE", 6), ("", 0)] {
            at_its_limits(&id, stage);
            sw::store::tasks::set(&id, json!({ "runner": null })).unwrap();
            marked(marker);
            // a session's --anyway is refused outright (finish_line.rs): only Jean's own
            if cmd[0] == "retry" { sw::actions::finish_line::retry(&id).unwrap(); } else if cmd[2..] == ["--anyway"] && !marker.is_empty() { common::pilot::refused(&cmd); } else { ok(&cmd); }
            marked("");
            assert_eq!(sw::finish::rounds::spent(&task(&id)), want, "{cmd:?} {marker}");
            // a new delegation also starts the task's own counts again, when it is yours
            if cmd[0] == "delegate" { assert_eq!(counts(&id).0, if want == 0 { vec![0; 4] } else { vec![3; 4] }, "{marker}"); }
            sw::runner::drain_jobs(&|_, _, _| {});
        }
    }
}

#[test]
fn carrying_on_at_a_limit_gives_it_once_more_only_on_your_word() {
    let w = world();
    let id = at_work(&w);
    for (marker, want) in [("CLAUDECODE", kept()), ("", yours())] {
        at_its_limits(&id, "stopped");
        marked(marker);
        if marker.is_empty() { ok(&["retry", &id]); } else { common::pilot::refused(&["retry", &id]); }
        marked("");
        assert_eq!((counts(&id), task(&id).s("stage")), (want, if marker.is_empty() { "working" } else { "stopped" }), "{marker}");
        sw::runner::drain_jobs(&|_, _, _| {});
    }
}

#[test]
fn the_boards_key_on_another_machines_task_says_it_is_you_a_session_there_does_not() {
    let w = world();
    let sent = w.base.join("ssh-sent");
    let ssh = w.base.join("ssh");
    std::fs::write(&ssh, format!("#!/bin/sh\necho \"$2\" >> {}\necho '{{\"ok\":true,\"msg\":\"Sent\"}}'\n", sent.display())).unwrap();
    std::fs::set_permissions(&ssh, std::os::unix::fs::PermissionsExt::from_mode(0o755)).unwrap();
    unsafe { std::env::set_var("HERDR_PROJECTS_SSH", &ssh) };
    let m = || sw::remote::Machine { id: "vm".into(), target: "vm".into(), session: String::new(), label: "vm".into() };
    marked("CLAUDECODE");
    sw::board::job::run(sw::board::job::Job::Far { machine: m(), host: "vm".into(), action: "retry".into(), req: json!({ "id": "web/1" }), quiet: false });
    marked("");
    unsafe { std::env::remove_var("HERDR_PROJECTS_SSH") };
    let line = std::fs::read_to_string(&sent).unwrap();
    let req: Value = serde_json::from_slice(&sw::util::unbase64(line.split_whitespace().last().unwrap()).unwrap()).unwrap();
    assert_eq!(req.s("by"), "you");
}

/// A text typed in the pane starts the turn and changes no count: nothing says whether you or an agent (`herdr agent
/// prompt`) typed it. Seen as its turn starts (also after a stop at its tokens), as it ends, or by its turn-end report.
#[test]
fn a_text_typed_in_the_pane_changes_no_count() {
    for seen in ["starts", "starts at its tokens", "ends", "reported"] {
        let w = world();
        let id = to_approval(&w, "Typed");
        let t = task(&id);
        let pane = t.at("link").t("pane");
        sw::clock::set(Some(sw::clock::now() + 60_000));
        sw::store::tasks::set(&id, json!({ "checkFails": 3, "reviewRounds": 3, "prRounds": 3, "syncRepairs": 3 })).unwrap();
        if seen == "starts at its tokens" { sw::store::tasks::set(&id, json!({ "stage": "stopped", "stopSeq": 0, "sawIdleAfterStop": true, "spent": { "total": 900, "base": 0 }, "limitStop": { "what": "tokens", "limit": "500", "role": "reviewer", "used": 900 } })).unwrap(); }
        w.patch(|s| {
            let seq = s.i("seq") + 5; s["seq"] = json!(seq);
            for p in s["panes"].as_array_mut().unwrap() { if p.s("pane_id") == pane {
                let a = &mut p["agent"]; a["seq"] = json!(seq);
                if seen.starts_with("starts") { a["status"] = json!("working"); } else { a["status"] = json!("idle"); a["completion"] = json!(seq); }
            } }
        });
        if seen == "reported" {
            std::fs::write(std::path::Path::new(t.s("worktree")).join("f.txt"), "v2\n").unwrap();
            let tokens: Value = serde_json::from_str(&std::fs::read_to_string(sw::store::files::dir_of(&id).join("tokens.json")).unwrap()).unwrap();
            sw::turn::turn_ended(&id, "agent", &tokens.t("agent"), 0, &[json!({ "session_id": "s1" }).to_string()]);
            sw::runner::drain_jobs(&|job, id, extra| { sw::jobs::run_job(job, id, extra); });
        } else { sw::hook::on_pane(&w.socket, &pane); }
        let t = task(&id);
        assert_eq!((counts(&id).0, t.s("stage"), t.at("spent").i("base")), (vec![3; 4], "working", 0), "{seen}");
        assert_eq!(said_by(&id), vec!["session"], "{seen}");
    }
}
/// The reviewer's proof: a session's `herdr agent prompt` to the pane of a task.
#[test]
fn an_agents_prompt_to_the_pane_changes_no_count() {
    let w = world();
    let id = to_approval(&w, "Prompted");
    sw::clock::set(Some(sw::clock::now() + 60_000));
    sw::store::tasks::set(&id, json!({ "checkFails": 3, "reviewRounds": 3, "prRounds": 3, "syncRepairs": 3 })).unwrap();
    w.script(json!({ "worker": [{ "status": "working" }] }));
    let pane = task(&id).at("link").t("pane");
    marked("CODEX_THREAD_ID");
    sw::herdr::Herdr::new(Some(w.socket.clone())).agent_prompt(&pane, "Go on.").unwrap();
    sw::hook::on_pane(&w.socket, &pane);
    marked("");
    let t = task(&id);
    assert_eq!((t.s("stage"), t.s("turnBy"), counts(&id).0), ("working", "typed", vec![3; 4]));
    assert_eq!(said_by(&id), vec!["session"]);
    assert_eq!(sw::store::said_by::senders(&id).of(&[("Go on.", sw::clock::now())]), vec!["session"], "nor is it yours in its chat");
}
