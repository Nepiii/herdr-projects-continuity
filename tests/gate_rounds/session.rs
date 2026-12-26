//! An ordinary session (a Claude Code you talk to, no task's) starts a task stopped at the review limit again under
//! `approve.coordinator yes`, by `tell` and `retry`, once between two restarts of yours or of a coordinator; a task's agent
//! or reviewer and what they run never do, nor what cannot be told (docs/who-speaks.md).
use super::limit::{limits, motif, tck_0001};
use crate::common;
use common::pilot::{in_pane, ok, refused};
use common::*;
use serde_json::{json, Value};
use sw::json::*;
use sw::who_speaks::ordinary::{line_above, set_above};

const VARS: [&str; 4] = ["CLAUDECODE", "CLAUDE_CODE_SESSION_ATTENDED", "CLAUDE_PID", "CLAUDE_CODE_SESSION_ID"];
const PID: i32 = 4242;
fn var(k: &str, v: &str) { unsafe { if v.is_empty() { std::env::remove_var(k) } else { std::env::set_var(k, v) } } }
/// The commands `f` runs come from the shell tool of a Claude Code you talk to; `above`: what a process between it and
/// the command, or over it, was started with.
fn in_session<T>(above: &[(&str, &str)], f: impl FnOnce() -> T) -> T {
    for (k, v) in VARS.iter().zip(["1", "1", "4242", "370acf36-068f-4c80"]) { var(k, v); }
    set_above(Some(vec![(9001, vec![]), (PID, vec![]), (77, above.iter().map(|(k, v)| (k.to_string(), v.to_string())).collect())]));
    let out = f();
    for k in VARS { var(k, ""); }
    set_above(None);
    out
}
fn stopped_task(w: &World, yes: bool) -> String {
    let id = tck_0001(w);
    assert_eq!(motif(&id), "limite-revue");
    if yes { ok(&["set", "approve.coordinator", "yes"]); }
    in_pane(w, "");
    id
}
/// Stopped at the limit once more, as after new rounds that failed.
fn stop_again(id: &str) {
    sw::store::tasks::reopen(id, |t| {
        t.put("stage", "failed"); t.put("blocked", json!({ "motif": "limite-revue", "msg": "7" })); t.put("autoRounds", json!({ "n": 7, "why": ["check"] })); t.put("reviewRounds", 3);
        t.put("failure", json!({ "stage": "check", "title": "The check failed", "detail": "boom", "agentCanFix": true }));
        Ok(sw::store::tasks::Change::Write)
    }).unwrap();
}
fn kept(id: &str) -> Vec<Value> { task(id).arr("coordinatorApprovals").to_vec() }
fn points_to_the_coordinator(why: &str, id: &str) {
    assert!(why.contains(id) && why.contains("limite-revue") && why.contains("herdr-projects coordinator --project proj tell \""), "{why}");
    assert!(!why.contains("only the human"), "{why}");
}
/// Refused, and nothing of the task changed.
fn stays(id: &str, args: &[&str]) -> String { let before = task(id); let why = refused(args); assert_eq!(task(id), before, "{args:?}"); why }

#[test]
fn an_ordinary_sessions_tell_and_retry_start_it_again_kept_and_told_as_a_coordinators() {
    for cmd in ["tell", "retry"] {
        let w = limits(false);
        let id = stopped_task(&w, true);
        ok(&["set", "board.notify", "notify-me"]);
        sw::store::tasks::set(&id, json!({ "checkFails": 2 })).unwrap();
        w.script(json!({ "worker": (0..9).map(|_| json!({ "status": "working" })).collect::<Vec<_>>() }));
        sw::runner::drain_jobs(&|_, _, _| {});
        std::env::set_current_dir(&w.root).unwrap(); // your own checkout is no task's
        in_session(&[], || ok(&[cmd, &id, "Jean agrees with the rule."]));
        let t = task(&id);
        assert_eq!((t.s("stage"), motif(&id).as_str(), t.i("reviewRounds"), t.i("checkFails")), ("working", "", 0, 0), "{cmd}");
        if cmd == "retry" { assert_eq!(sw::finish::rounds::spent(&t), 0); }
        assert!(prompts(&w, t.at("link").s("pane")).last().unwrap().contains("Jean agrees with the rule."), "{cmd}");
        let k = kept(&id);
        assert_eq!((k.len(), k[0].s("what"), k[0].s("by"), k[0].s("session")), (1, "relance", "session Claude 370acf36", "370acf36-068f-4c80"), "{k:?}");
        let ran = std::cell::RefCell::new(vec![]);
        sw::runner::drain_jobs(&|job, _, env| if job == "notify" { ran.borrow_mut().extend(env.to_vec()); });
        let ran = ran.into_inner();
        assert!(ran.contains(&"HERDR_PROJECTS_EVENT=relancé par une session".to_string()), "{ran:?}");
        assert!(ran.iter().any(|e| e.contains("relancé à la limite de revue par session Claude 370acf36")), "{ran:?}");
    }
}

#[test]
fn a_sessions_second_restart_is_refused_until_the_human_or_a_coordinator_starts_it_again() {
    let w = limits(false);
    let id = stopped_task(&w, true);
    w.script(json!({ "worker": (0..40).map(|_| json!({ "status": "working" })).collect::<Vec<_>>() }));
    in_session(&[], || ok(&["tell", &id, "Go on."]));
    let coordinator = || { let _co = sw::who_speaks::from_afar("coordinator"); sw::actions::finish_line::retry(&id).unwrap(); };
    let human = || { ok(&["retry", &id]); };
    let by_you = || { ok(&["tell", &id, "Go on."]); };
    for again in [&human as &dyn Fn(), &coordinator, &by_you] {
        stop_again(&id);
        for cmd in ["tell", "retry"] {
            let why = in_session(&[], || stays(&id, &[cmd, &id, "Once more."]));
            points_to_the_coordinator(&why, &id);
            assert!(why.contains("already"), "{why}");
        }
        again();
        assert_eq!(task(&id).s("stage"), "working");
        stop_again(&id);
        in_session(&[], || ok(&["retry", &id, "Go on."]));
        assert_eq!(task(&id).s("stage"), "working");
    }
}

#[test]
fn a_tasks_agent_or_reviewer_stays_refused_from_a_subprocess_or_another_folder_too() {
    let w = limits(false);
    let id = stopped_task(&w, true);
    let worker = task(&id).at("link").t("pane");
    w.script(json!({ "worker": [{ "status": "working" }] }));
    let other = w.add("Another");
    delegate(&other); settle(&other);
    sw::store::tasks::update(&other, |t| { t.obj_mut("link").put("reviewer", json!({ "pane": "w9:p9" })); Ok(sw::store::tasks::Change::Write) }).unwrap();
    let agent = task(&other).at("link").t("pane");
    let tree = task(&other).t("worktree");
    let elsewhere = w.base.join("elsewhere");
    std::fs::create_dir_all(&elsewhere).unwrap();
    let tmp = sw::temp::of(&task(&other)).display().to_string();
    let no = |what: &str, pane: &str, above: &[(&str, &str)]| {
        for cmd in ["tell", "retry"] {
            in_pane(&w, pane);
            let why = in_session(above, || stays(&id, &[cmd, &id, "Go on."]));
            in_pane(&w, "");
            assert!(why.contains("limite-revue"), "{what}: {why}");
            points_to_the_coordinator(&why, &id);
        }
    };
    for dir in [&w.root, &elsewhere] {
        std::env::set_current_dir(dir).unwrap();
        no("its own agent's pane", &worker, &[]);
        no("another task's agent's pane", &agent, &[]);
        no("another task's reviewer's pane", "w9:p9", &[]);
        // a subprocess that does not say its pane any more: what it runs under does
        no("under an agent's pane", "", &[("HERDR_PANE_ID", &agent)]);
        no("under a reviewer's pane", "", &[("HERDR_PANE_ID", "w9:p9")]);
        no("under a program started for a task", "", &[("HERDR_PROJECTS_ID", &other)]);
        no("under one with a task's temporary folder", "", &[("TMPDIR", &tmp)]);
        no("beside an agent, in its task's own space", &format!("{}:p77", agent.split(':').next().unwrap()), &[]);
    }
    std::env::set_current_dir(&tree).unwrap();
    no("in a task's worktree", "", &[]);
    std::env::set_current_dir(&w.root).unwrap();
}

#[test]
fn what_cannot_be_told_to_be_a_session_you_talk_to_stays_refused() {
    let w = limits(false);
    let id = stopped_task(&w, true);
    let no = |what: &str| { for cmd in ["tell", "retry"] { let why = stays(&id, &[cmd, &id, "Go on."]); points_to_the_coordinator(&why, &id); assert!(why.contains("limite-revue"), "{what}"); } };
    in_session(&[], || { var("CLAUDE_CODE_SESSION_ATTENDED", "0"); no("claude -p"); var("CLAUDE_CODE_SESSION_ATTENDED", ""); no("one that does not say"); });
    in_session(&[], || { var("CLAUDE_PID", "4343"); no("left its Claude: not under it any more"); var("CLAUDE_PID", ""); no("no pid"); });
    in_session(&[], || { var("CLAUDE_CODE_SESSION_ID", ""); no("one that does not say which it is"); });
    in_session(&[], || { set_above(Some(vec![])); no("nothing says what it runs under"); });
    in_session(&[], || { var("CLAUDECODE", ""); var("CODEX_THREAD_ID", "1"); no("Codex does not say whether someone is there"); var("CODEX_THREAD_ID", ""); });
    in_session(&[], || { let _far = sw::who_speaks::from_afar("session"); no("another machine's"); });
    sw::who_speaks::set_terminal(Some(false)); no("a service"); sw::who_speaks::set_terminal(Some(true));
}

#[test]
fn an_ordinary_session_still_cannot_review_fix_approve_nor_pass_a_limit_of_tokens() {
    let w = limits(false);
    let id = stopped_task(&w, true);
    for cmd in ["review", "fix"] { let why = in_session(&[], || stays(&id, &[cmd, &id])); points_to_the_coordinator(&why, &id); }
    let why = in_session(&[], || stays(&id, &["approve", &id, "--anyway"]));
    assert!(why.contains("coordinator --project proj tell") && !why.contains("Jean's own"), "{why}");
    in_session(&[], || { stays(&id, &["approve", &id]); stays(&id, &["set", "approve.coordinator", "no"]); });
    // approve answers an agent's permission prompt by a message to it: not a restart either
    let set = |v: Value| { sw::store::tasks::reopen(&id, |t| { for (k, x) in obj(v) { t.insert(k, x); } Ok(sw::store::tasks::Change::Write) }).unwrap(); };
    set(json!({ "stage": "asks", "kind": "permission" }));
    points_to_the_coordinator(&in_session(&[], || stays(&id, &["approve", &id])), &id);
    // stopped at its tokens
    set(json!({ "stage": "stopped", "kind": null, "blocked": { "motif": "limite-budget", "msg": "900 tokens" }, "spent": { "total": 900, "base": 0 }, "limitStop": { "what": "tokens", "limit": "500", "role": "agent", "used": 900 } }));
    for args in [vec!["tell", &id, "Go on."], vec!["retry", &id], vec!["finish", &id]] { in_session(&[], || stays(&id, &args)); }
    assert!(kept(&id).is_empty());
}

#[test]
fn without_the_setting_an_ordinary_session_is_refused_as_before() {
    let w = limits(false);
    let id = stopped_task(&w, false);
    for cmd in ["tell", "retry", "review", "fix"] {
        let why = in_session(&[], || stays(&id, &if ["tell", "retry"].contains(&cmd) { vec![cmd, &id, "Go on."] } else { vec![cmd, &id] }));
        assert!(why.contains("stopped at the review limit (limite-revue): only the human starts it again."), "{why}");
    }
}

/// The real system: a program started with an empty environment under one that has a task's is still seen under it.
#[test]
fn real_programs_a_process_with_an_emptied_environment_is_seen_under_what_started_it() {
    use std::io::BufRead;
    use std::process::{Command, Stdio};
    let _one = one_at_a_time();
    let mut c = Command::new("/bin/sh").args(["-c", "/usr/bin/env -i /bin/sh -c 'echo $$; read x; :'; :"]).env("HERDR_PROJECTS_ID", "proj/7").stdin(Stdio::piped()).stdout(Stdio::piped()).spawn().unwrap();
    let mut said = String::new();
    std::io::BufReader::new(c.stdout.take().unwrap()).read_line(&mut said).unwrap();
    let line = line_above(said.trim().parse().unwrap());
    drop(c.stdin.take());
    c.wait().unwrap();
    let id = |e: &[(String, String)]| e.iter().any(|(k, v)| k == "HERDR_PROJECTS_ID" && v == "proj/7");
    assert!(!id(&line[0].1), "its own environment is empty: {:?}", line[0]);
    assert!(line.iter().any(|(p, e)| *p == c.id() as i32 && id(e)), "{:?}", line.iter().map(|l| l.0).collect::<Vec<_>>());
}
