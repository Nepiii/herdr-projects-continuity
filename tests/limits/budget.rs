//! The token net (`limite-budget`): a task at its tokens stops under a motif only the board sets, and only the human
//! starts it again or changes a `limit.*`; a repo's file never does. The fallback's tokens are the task's too.
use crate::common;
use common::pilot::{in_pane, ok, refused};
use common::*;
use serde_json::{json, Value};
use std::path::Path;
use sw::json::*;
use sw::limits::run::used_of;
use sw::store::settings::lookup::{setting_text, Scope};

fn line(file: &Path, o: Value) { use std::io::Write; std::fs::OpenOptions::new().create(true).append(true).open(file).unwrap().write_all(format!("{o}\n").as_bytes()).unwrap(); }
fn marked(m: &str) { for k in ["CLAUDECODE", "AI_AGENT", "CODEX_THREAD_ID"] { unsafe { std::env::remove_var(k) } } if !m.is_empty() { unsafe { std::env::set_var(m, "1") } } }
fn as_session(f: impl FnOnce()) { marked("CLAUDECODE"); f(); marked(""); }
/// A task whose agent's turn ended over its tokens, its work in the folder.
pub(super) fn over(w: &World) -> String {
    w.script(json!({ "worker": vec![json!({ "status": "working" }); 6] }));
    let id = w.add("Long work");
    ok(&["delegate", &id, "--limit.tokens", "500k"]);
    assert_eq!(settle(&id).s("stage"), "working");
    sw::store::marks::set_token(&id, "agent", "tok", 0).unwrap();
    std::fs::write(Path::new(task(&id).s("worktree")).join("f.txt"), "v1\n").unwrap();
    let file = w.base.join("conversation.jsonl");
    let at = sw::clock::now();
    line(&file, json!({ "type": "user", "uuid": "u1", "timestamp": sw::clock::iso(at - 1000), "message": { "role": "user", "content": "Go on." } }));
    line(&file, json!({ "type": "assistant", "uuid": "a1", "timestamp": sw::clock::iso(at), "message": { "id": "m1", "role": "assistant", "stop_reason": "end_turn", "usage": { "input_tokens": 10, "cache_creation_input_tokens": 20, "cache_read_input_tokens": 599960, "output_tokens": 10 }, "content": [{ "type": "text", "text": "Done." }] } }));
    ready(&id);
    let p = task(&id).at("link").t("pane");
    w.patch(|s| { let seq = s.i("seq") + 1; s["seq"] = json!(seq); for x in s["panes"].as_array_mut().unwrap() { if x.s("pane_id") == p { x["agent"]["status"] = json!("done"); x["agent"]["seq"] = json!(seq); x["agent"]["completion"] = json!(seq); } } });
    on_pane(w, &p);
    sw::turn::turn_ended(&id, "agent", "tok", 0, &[json!({ "session_id": "s1", "transcript_path": file.display().to_string() }).to_string()]);
    settle(&id);
    id
}
fn tick(w: &World) { let c = |id: &str| { let _ = sw::actions::limits::carry_on(id, true); }; sw::limits::tick::limits_tick(&sw::flow::live::board_for(&w.socket), sw::clock::now() + 10_000, Some(&c)); }
fn n_prompts(w: &World, id: &str) -> usize { prompts(w, task(id).at("link").s("pane")).len() }

#[test]
fn at_its_tokens_a_task_stops_under_limite_budget_and_only_your_retry_starts_it_again() {
    let w = world_with(Opts { repo: true, settings: json!({ "merge.by": "itself", "review.when": "never" }), ..Default::default() });
    let id = over(&w);
    let t = task(&id);
    assert_eq!((t.s("stage"), t.s("msg"), t.at("blocked").s("motif"), used_of(&t), sw::notify::event_of(&t)), ("stopped", "stopped at 500k tokens", "limite-budget", 600000.0, "needs you"), "{}", t.at("failure"));
    assert_eq!(std::fs::read_to_string(Path::new(t.s("worktree")).join("f.txt")).unwrap(), "v1\n");
    sw::housekeeping::housekeeping(&w.socket, sw::housekeeping::Force::Yes); settle(&id);
    assert!(task(&id).s("stage") == "stopped" && !w.root.join("f.txt").exists(), "nothing merges");
    // Nothing a session does starts it again, takes the stop off, or is noted in its chat. Nor does a provenance nobody knows.
    let (before, n) = (task(&id), n_prompts(&w, &id));
    let pane = before.at("link").t("pane");
    let tries: [&[&str]; 8] = [&["tell", &id, "Go on."], &["retry", &id], &["finish", &id], &["stop", &id], &["delegate", &id], &["report", &id, "--state", "blocked", "--motif", "regle-metier", "--msg", "why", "--question", "May I continue?", "--suggest", "Yes, continue.", "--pourquoi", "The work is ready for a decision."], &["report", &id, "--state", "idle"], &["report", &id, "--state", "done"]];
    let who: [(&str, &dyn Fn(bool)); 3] = [("claude", &|on| marked(if on { "CLAUDECODE" } else { "" })), ("no terminal", &|on| sw::who_speaks::set_terminal(Some(!on))), ("its pane", &|on| in_pane(&w, if on { &pane } else { "" }))];
    for (what, speak) in who {
        for args in tries {
            speak(true);
            let why = refused(args);
            speak(false);
            if what != "its pane" { assert!(why.contains("only the human"), "{args:?}: {why}"); }
            assert_eq!((task(&id).at("limitStop"), task(&id).s("stage"), n_prompts(&w, &id)), (before.at("limitStop"), "stopped", n), "{what} {args:?}");
        }
    }
    assert!(sw::store::files::read_lines(&sw::store::files::dir_of(&id).join("said-by.jsonl")).iter().all(|e| e.s("by") != "session"));
    // Nothing starts it by itself either: not a higher limit, not settings that cannot be read.
    for raise in [Some("5m"), Some("none"), None] {
        match raise { Some(v) => { ok(&["set", "limit.tokens", v, "--task", &id]); } None => { ok(&["unset", "limit.tokens", "--task", &id]); std::fs::write(sw::store::settings::places::config_file(), "{").unwrap(); } }
        tick(&w); settle(&id);
        assert_eq!((task(&id).s("stage"), n_prompts(&w, &id)), ("stopped", n), "{raise:?}");
    }
    std::fs::remove_file(sw::store::settings::places::config_file()).unwrap();
    ok(&["set", "limit.tokens", "500k", "--task", &id]);
    ok(&["retry", &id]);
    let t = task(&id);
    assert_eq!((t.s("stage"), t.at("limitStop").is_null(), t.at("blocked").is_null(), used_of(&t), n_prompts(&w, &id)), ("working", true, true, 0.0, n + 1));
    sw::runner::JOBS.with(|j| j.borrow_mut().clear());
}

#[test]
fn your_finish_takes_the_work_as_it_is_and_your_stop_takes_the_motif_off() {
    for cmd in ["finish", "stop"] {
        let w = world_with(Opts { repo: true, settings: json!({ "review.when": "never" }), ..Default::default() });
        let id = over(&w);
        assert_eq!(task(&id).at("blocked").s("motif"), "limite-budget");
        ok(&[cmd, &id]);
        let t = task(&id);
        assert_eq!((t.s("stage"), t.at("limitStop").is_null(), t.at("blocked").is_null()), (if cmd == "finish" { "checking" } else { "stopped" }, true, true), "{cmd}");
        sw::runner::JOBS.with(|j| j.borrow_mut().clear());
    }
}

#[test]
fn a_repos_own_file_neither_sets_nor_lifts_a_limit() {
    let w = world();
    let id = w.add("Net");
    ok(&["set", "limit.tokens", "1m"]);
    for body in [r#"{ "limit": { "tokens": "none", "time": "9h" } }"#, r#"{ "limit.tokens": "9m", "limit.time": "9h" }"#, r#"{ "limit": "none" }"#, "{ not json"] {
        std::fs::write(w.root.join(".herdr-projects.json"), body).unwrap();
        let (facts, problems) = sw::store::settings::places::repo_file(&w.root, None);
        assert!(facts.is_empty() && !problems.is_empty(), "{body}: {facts:?} {problems:?}");
        assert_eq!((setting_text("limit.tokens", Some(&task(&id))), setting_text("limit.time", Some(&task(&id)))), ("1m".into(), "none".into()), "{body}");
    }
    ok(&["unset", "limit.tokens"]);
    std::fs::write(w.root.join(".herdr-projects.json"), r#"{ "limit": { "tokens": "9m" } }"#).unwrap();
    assert_eq!(sw::store::settings::lookup::lookup("limit.tokens", &Scope::task(&task(&id)), &sw::store::settings::places::yours()).unwrap().place, "builtin");
}

#[test]
fn a_session_changes_no_limit_and_you_do() {
    let w = world();
    let id = w.add("Net");
    ok(&["automations", "add", "Nightly", "--prompt", "Look.", "--schedule", "daily 09:00", "--repo", "proj"]);
    ok(&["set", "limit.tokens", "1m"]);
    let seen = || (setting_text("limit.tokens", Some(&task(&id))), setting_text("limit.time", Some(&task(&id))), sw::store::tasks::list(Default::default()).len());
    let before = seen();
    let cases: [&[&str]; 10] = [&["set", "limit.tokens", "9m"], &["set", "limit.time", "9h"], &["set", "limit.tokens", "none", "--task", &id], &["set", "limit.tokens", "9m", "--repo", "proj"], &["unset", "limit.tokens"], &["set", "limit.tokens", "9m", "--automation", "Nightly"],
        &["delegate", &id, "--limit.tokens", "9m"], &["delegate", &id, "--no-limit.tokens"], &["add", "Other", "--limit.time=9h"], &["automations", "add", "More", "--prompt", "x", "--schedule", "daily 09:00", "--limit.tokens", "9m"]];
    for args in cases {
        for (on, off) in [("CLAUDECODE", ""), ("CODEX_THREAD_ID", ""), ("AI_AGENT", "")] { marked(on); let why = refused(args); marked(off); assert!(why.contains("only the human changes a limit"), "{args:?}: {why}"); }
        sw::who_speaks::set_terminal(Some(false)); refused(args); sw::who_speaks::set_terminal(Some(true));
        assert_eq!(seen(), before, "{args:?}");
    }
    // Another machine's request that says it is a session, or does not say; a value of no kind changes nothing either.
    for by in ["session", "coordinator", ""] {
        for (what, req) in [("do", json!({ "action": "set", "id": id, "name": "limit.tokens", "value": "9m", "by": by })), ("do", json!({ "action": "set", "id": id, "name": "limit.tokens", "by": by })), ("add", json!({ "title": "Far", "repo": "proj", "own": { "limit.tokens": "9m" }, "by": by }))] {
            // Refused: an error, or an answer that says so with its task's id (remote/act.rs: with_id).
            assert!(sw::remote::door(what, &req).map_or(true, |a| a.at("ok") == &json!(false)), "{what} {by}");
            assert_eq!(seen(), before);
        }
    }
    as_session(|| { ok(&["set", "review.rounds", "2", "--task", &id]); }); // its other settings are as they were
    ok(&["set", "limit.tokens", "9m", "--task", &id]);
    ok(&["set", "limit.time", "9h", "--task", &id]);
    assert_eq!((seen().0, seen().1), ("9m".into(), "9h".into()));
    assert!(sw::remote::door("do", &json!({ "action": "set", "id": id, "name": "limit.tokens", "value": "8m", "by": "you" })).is_ok());
    assert!(sw::remote::door("add", &json!({ "title": "Far", "repo": "proj", "own": { "limit.tokens": "7m" }, "by": "you" })).is_ok());
}

#[test]
fn a_report_with_limite_budget_is_refused_whoever_gives_it() {
    let w = world();
    w.script(json!({ "worker": [{ "status": "working" }] }));
    let id = w.add("Net");
    delegate(&id); settle(&id);
    let (before, pane) = (task(&id), task(&id).at("link").t("pane"));
    for who in [pane.as_str(), ""] {
        in_pane(&w, who);
        let why = refused(&["report", &id, "--state", "blocked", "--motif", "limite-budget", "--msg", "why"]);
        assert!(why.contains("only the board sets limite-budget"), "{why}");
        assert_eq!(task(&id), before);
    }
    in_pane(&w, "");
}

#[test]
fn the_fallbacks_tokens_are_the_tasks_too_and_stop_it() {
    let w = cut_world("30,30", json!({ "worker.fallback": "codex", "limit.tokens": "100k", "review.when": "never" }));
    w.script(json!({ "worker": [{ "files": { "half.txt": "half\n" }, "commit": "half", "ends": "claude-spent-usage-limit-made" }, { "files": { "f.txt": "v1\n" }, "commit": "v1", "note": "Did it.", "ends": "codex-counted-made" }] }));
    let id = w.add("Runs out");
    delegate(&id);
    let t = settle(&id);
    assert_eq!(starts(&w), vec!["claude", "codex"]);
    assert_eq!((t.s("agent"), t.at("spent").f("total"), t.s("stage"), t.at("blocked").s("motif")), ("codex", 105000.0, "stopped", "limite-budget"), "{} {}", t.at("spent"), t.s("msg"));
}

#[test]
fn an_agent_cut_off_at_its_tokens_stops_and_no_fallback_starts() {
    let w = cut_world("30,30", json!({ "worker.fallback": "codex", "limit.tokens": "60k", "review.when": "never" }));
    w.script(json!({ "worker": [{ "files": { "half.txt": "half\n" }, "commit": "half", "ends": "claude-spent-usage-limit-made" }, { "status": "working" }] }));
    let id = w.add("At its tokens");
    delegate(&id);
    let t = settle(&id);
    assert_eq!(starts(&w), vec!["claude"]);
    assert_eq!((t.s("agent"), t.s("stage"), t.at("blocked").s("motif"), t.at("spent").f("total")), ("claude", "stopped", "limite-budget", 60000.0), "{}", t.at("failure"));
    assert_eq!(sw::finish::rounds::spent(&t), 0);
    assert!(Path::new(t.s("worktree")).join("half.txt").exists());
}

#[test]
fn a_far_sessions_settings_never_replace_this_machines_limits_yours_do() {
    let w = world();
    w.add("Here");
    ok(&["set", "limit.tokens", "1m", "--repo", "proj"]);
    ok(&["set", "limit.time", "3h"]);
    let limits = |id: &str| (setting_text("limit.tokens", Some(&task(id))), setting_text("limit.time", Some(&task(id))));
    let add = |by: Value, settings: Value| { let mut req = json!({ "title": "Far", "repo": "proj", "settings": settings, "from": "mac" }); if !by.is_null() { req["by"] = by; } sw::remote::door("add", &req).unwrap().t("id") };
    for by in [json!("session"), json!("coordinator"), json!("who"), json!(7), Value::Null] {
        for sent in [json!({}), json!({ "review.rounds": 2 }), json!({ "limit.tokens": "none", "limit.time": "none" }), json!({ "limit.tokens": "9m", "review.rounds": 2 })] {
            let id = add(by.clone(), sent.clone());
            assert_eq!(limits(&id), ("1m".into(), "3h".into()), "{by} {sent}");
            assert!(sw::limits::run::limit_said(&task(&id)));
            if sent.has("review.rounds") { assert_eq!(setting_text("review.rounds", Some(&task(&id))), "2"); }
        }
    }
    let id = add(json!("you"), json!({ "limit.tokens": "5m" }));
    assert_eq!(limits(&id), ("5m".into(), "3h".into()), "yours travel; what they do not say is this machine's");
    // a session that starts it later takes none of yours away
    sw::remote::door("do", &json!({ "action": "tell", "id": id, "text": "Go.", "by": "session", "settings": { "limit.tokens": "none" } })).unwrap();
    assert_eq!(limits(&id), ("5m".into(), "3h".into()));
    sw::runner::JOBS.with(|j| j.borrow_mut().clear());
}

#[test]
fn the_panel_of_a_task_at_its_tokens_promises_no_start_by_itself() {
    let w = world_with(Opts { repo: true, settings: json!({ "review.when": "never" }), ..Default::default() });
    let _id = over(&w);
    let mut b = common::board::open(&w.root, 70);
    b.press(&["alt+t"]);
    let panel = b.text();
    assert!(panel.contains("Stopped at a limit") && !panel.contains("by itself"), "{panel}");
}

/// Whatever cut it off, with a stand-in or none: at its tokens it stops under its motif, and the quota's reset starts nothing.
#[test]
fn an_agent_cut_off_by_anything_at_its_tokens_stops_under_limite_budget() {
    for ends in ["claude-2.1.322-weekly-usage-limit", "claude-usage-limit-made", "claude-model-not-found", "claude-overloaded-made", "claude-rate-limit-made"] {
        for fallback in ["none", "codex"] {
            let w = cut_world("30,30", json!({ "worker.fallback": fallback, "limit.tokens": "60k", "review.when": "never" }));
            w.script(json!({ "worker": [{ "status": "working" }, { "status": "working" }] }));
            let id = w.add("Both at once");
            delegate(&id); settle(&id);
            let file = w.base.join("both.jsonl");
            let at = sw::clock::now();
            line(&file, json!({ "type": "user", "uuid": "u1", "timestamp": sw::clock::iso(at - 1000), "message": { "role": "user", "content": "Go on." } }));
            for (n, mut l) in common::endings::fixture("claude-review-60k-made").into_iter().chain(common::endings::fixture(ends)).enumerate() { l["timestamp"] = json!(sw::clock::iso(at + n as i64)); line(&file, l); }
            sw::store::marks::set_token(&id, "agent", "tok", 0).unwrap();
            let p = task(&id).at("link").t("pane");
            w.patch(|s| { let seq = s.i("seq") + 1; s["seq"] = json!(seq); for x in s["panes"].as_array_mut().unwrap() { if x.s("pane_id") == p { x["agent"]["status"] = json!("done"); x["agent"]["seq"] = json!(seq); x["agent"]["completion"] = json!(seq); } } });
            on_pane(&w, &p);
            sw::turn::turn_ended(&id, "agent", "tok", 0, &[json!({ "session_id": "s1", "transcript_path": file.display().to_string() }).to_string()]);
            let t = settle(&id);
            assert_eq!((t.s("stage"), t.at("blocked").s("motif"), used_of(&t) >= 60000.0, starts(&w).len()), ("stopped", "limite-budget", true, 1), "{ends} {fallback}: {} {}", t.at("failure"), t.at("spent"));
            assert!(sw::limits::usage::of(&t).is_none(), "{ends}: not the quota's to start again");
            sw::runner::JOBS.with(|j| j.borrow_mut().clear());
        }
    }
}

/// The reviewer's: your words for a machine without a coordinator, through the board's own job and that machine's door.
#[test]
fn a_human_dispatch_keeps_the_budget_sent_to_a_machine_without_a_coordinator() {
    let w = world();
    ok(&["set", "limit.tokens", "500k"]);
    let far = crate::far::Far::new(&w.base);
    far.answers("vm-a", "dispatch", &json!({ "ok": true, "msg": "added" }));
    let vm = sw::remote::Machine { label: "vm-a".into(), target: "me@vm-a".into(), ..Default::default() };
    // The board's key is yours, whatever started the board.
    as_session(|| { sw::board::job::run(sw::board::job::Job::Dispatch { machine: vm, text: "Fix the build".into(), delegate: false, about: String::new(), to: String::new(), quote: false }); });
    let sent = far.asked().into_iter().find(|a| a.1 == "dispatch").unwrap().2;
    assert_eq!((sent.at("settings").s("limit.tokens"), sent.s("by")), ("500k", "you"));
    // There: no limit of its own, or one of its own.
    for (own, by, want) in [(None, "you", "500k"), (Some("1m"), "you", "500k"), (None, "session", "none"), (Some("1m"), "session", "1m"), (Some("1m"), "coordinator", "1m"), (Some("1m"), "", "1m"), (Some("1m"), "who", "1m")] {
        match own { Some(v) => ok(&["set", "limit.tokens", v]), None => ok(&["unset", "limit.tokens"]) };
        let mut req = sent.clone(); req["by"] = json!(by);
        if by.is_empty() { req.as_object_mut().unwrap().shift_remove("by"); }
        let said = sw::remote::door("dispatch", &req).unwrap();
        assert!(said.s("msg").contains("added"), "{said}");
        let id = said.s("msg").split(": added").next().unwrap().to_string();
        assert_eq!(setting_text("limit.tokens", Some(&task(&id))), want, "{own:?} {by}");
    }
}
