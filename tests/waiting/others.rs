//! An agent that waits for someone else (`--kind other`: a client, a colleague): a wait like the others, with no check
//! and no review, but it does not need you. It stands under `waiting on others`, is not counted in Needs you, sends no
//! notification and fires no automation; a chat-only task keeps that kind; `tell` (the watcher's reply) wakes it.
use crate::common;
use common::*;
use serde_json::{json, Value};
use std::path::Path;
use sw::json::*;
use sw::shown::states::{group_of, needs_you, standing, GROUPS};

fn line(file: &Path, o: Value) { use std::io::Write; let mut f = std::fs::OpenOptions::new().create(true).append(true).open(file).unwrap(); writeln!(f, "{o}").unwrap(); }
fn prompt(file: &Path, at: i64, text: &str) { line(file, json!({ "type": "user", "uuid": format!("u{at}"), "timestamp": sw::clock::iso(at), "message": { "role": "user", "content": text } })); }
fn says(file: &Path, at: i64, text: &str) { line(file, json!({ "type": "assistant", "uuid": format!("a{at}"), "timestamp": sw::clock::iso(at), "message": { "id": format!("msg_{at}"), "role": "assistant", "stop_reason": "end_turn", "content": [{ "type": "text", "text": text }] } })); }
fn pane(w: &World, id: &str, status: &str) {
    let p = task(id).at("link").t("pane");
    w.patch(|s| { let seq = s.i("seq") + 1; s["seq"] = json!(seq); for x in s["panes"].as_array_mut().unwrap() { if x.s("pane_id") == p { x["agent"]["status"] = json!(status); x["agent"]["seq"] = json!(seq); x["agent"]["completion"] = json!(seq); } } });
    on_pane(w, &p);
}
fn reported(id: &str, file: &Path) { sw::turn::turn_ended(id, "agent", "tok", 0, &[json!({ "session_id": "s1", "transcript_path": file.display().to_string() }).to_string()]); }
fn waits_on(id: &str, kind: &str, msg: &str) -> sw::store::tasks::Task {
    sw::actions::filing::report(id, sw::actions::filing::Report { state: "blocked".into(), motif: Some("message-tiers".into()), kind: kind.into(), msg: msg.into(), own: "agent", ..Default::default() }).unwrap()
}
/// A task whose agent is at work, with its saved conversation begun a minute ago.
fn at_work(w: &World, settings: Vec<(String, Value)>) -> (String, std::path::PathBuf) {
    w.script(json!({ "worker": [{ "status": "working" }] }));
    let id = sw::actions::filing::add(&w.root, "Export for the client", sw::actions::filing::AddOpts { settings, ..Default::default() }).unwrap().t("id");
    delegate(&id);
    assert_eq!(settle(&id).s("stage"), "working");
    sw::store::marks::set_token(&id, "agent", "tok", 0).unwrap();
    let file = w.base.join("conversation.jsonl");
    prompt(&file, sw::clock::now() - 60000, "Go on.");
    (id, file)
}
/// It says it waits for Alex, and its turn ends: it waits, nothing is checked or reviewed.
fn stop_for_alex(w: &World, id: &str, file: &Path) -> Obj {
    waits_on(id, "other", "Waits for Alex's answer on the export format");
    says(file, task(id).at("blocked").i("at") + 1, "I asked Alex.");
    pane(w, id, "done"); reported(id, file);
    let t = settle(id);
    assert_eq!((t.s("stage"), t.s("kind"), t.s("msg"), t.arr("reviews").len()), ("asks", "other", "Waits for Alex's answer on the export format", 0), "{}", t.at("failure"));
    t
}

#[test]
fn a_task_that_waits_for_someone_else_stands_apart_from_needs_you_and_tell_wakes_it() {
    let w = world();
    let (id, file) = at_work(&w, vec![]);
    let t = stop_for_alex(&w, &id, &file);
    let r = row(&id);
    assert_eq!((r.s("state"), r.s("kind")), ("blocked", "other"));
    assert_eq!((group_of(&r), standing(&r).as_str(), needs_you(&r)), ("waiting on others", "waits for someone else", false));
    assert_eq!(GROUPS[..2], ["needs you", "waiting on others"], "right after needs you");
    // Nothing for you to hear about: no notification, no needs-you automation.
    assert_eq!(sw::notify::event_of(&t), "");
    assert!(!sw::automations::events::marks_of(&t).iter().any(|m| m.starts_with("needs-you")), "{:?}", sw::automations::events::marks_of(&t));
    // On the board: its own heading, its mark, and Needs you counts none.
    let mut b = common::board::open(&w.root, 30);
    let text = b.text();
    assert!(text.contains("waiting on others") && text.contains("Waits for Alex's answer"), "{text}");
    assert_eq!(b.s.show_n[sw::board::update::shows::NEEDS], 0, "{text}");
    assert!(!text.contains("▾ needs you"), "{text}");
    // Alex wrote back: the watcher runs `tell`, and the agent works again.
    w.script(json!({ "worker": [{ "status": "working" }] }));
    let a = sw::cli::flags::parse(&["tell", &id, "Alex says: CSV, semicolons."].map(String::from));
    sw::cli::tasks::command("tell", &a).unwrap_or_else(|e| panic!("tell: {}", e.msg));
    let t = task(&id);
    assert_eq!(t.s("stage"), "working", "{}", t.at("failure"));
    assert_eq!(row(&id).s("state"), "working");
}

#[test]
fn a_chat_only_task_keeps_the_kind_its_agent_gave() {
    let w = world();
    let (id, file) = at_work(&w, vec![("chat.only".into(), json!(true))]);
    assert!(sw::chat_only::is_chat(&task(&id)));
    stop_for_alex(&w, &id, &file);
    assert_eq!(group_of(&row(&id)), "waiting on others");
}

#[test]
fn the_kinds_an_agent_may_give_and_an_unknown_one_is_a_question() {
    let w = world();
    let (id, _) = at_work(&w, vec![]);
    assert_eq!(waits_on(&id, "colleague", "Who knows").s("kind"), "question");
    assert_eq!(waits_on(&id, "other", "Waits for Sam").s("kind"), "other");
    let rules = sw::delegate::rules::rules(&task(&id));
    assert!(rules.contains("--kind other with --motif message-tiers"), "{rules}");
    assert!(sw::cli::help::HELP.contains("--kind question|permission|auth|other"));
    // Its words and its mark, everywhere a waiting task's are.
    assert_eq!(sw::status_words::needs("other"), Some("waits for someone else"));
    assert_eq!(sw::shown::row_says::bare("other"), "Waits for someone else");
    let theme = sw::board::theme::Theme::default_dark(true);
    assert_eq!(theme.mark("blocked", "other"), "…");
    assert_eq!(sw::board::theme::marks::web_mark("blocked", "other"), "…");
    assert_eq!(sw::shown::states::status_ink(&row(&id)), sw::shown::ink::Ink::Peach);
}

#[test]
fn the_web_boards_line_says_it_and_its_dot_stays_quiet() {
    let w = world_with(Opts { repo: true, ..Default::default() });
    std::fs::write(sw::store::files::data_dir().join("view.json"), json!({ "cwd": w.root_str() }).to_string()).unwrap();
    let id = w.add("Export for the client");
    sw::actions::filing::report(&id, sw::actions::filing::Report { state: "blocked".into(), motif: Some("message-tiers".into()), kind: "other".into(), msg: "Waits for Alex".into(), ..Default::default() }).unwrap();
    let b = sw::webui::web::call("t", "boards", json!({ "role": "watch" }), "", None).unwrap();
    let here = &b.arr("boards")[0];
    assert_eq!((here.s("line"), here.s("dot")), ("1 waiting on others", "quiet"), "{b}");
}

#[test]
fn an_attempt_that_waits_for_someone_else_does_not_make_the_task_need_you() {
    use sw::attempts::words::{attempts_shown, mark_of};
    let at = sw::clock::now();
    let c = |letter: &str, more: Value| { let mut o = obj(json!({ "letter": letter, "agent": "claude", "settings": { "worker.agent": "claude" } })); for (k, v) in more.as_object().cloned().unwrap_or_default() { o.insert(k, v); } o };
    let other = c("A", json!({ "stage": "asks", "state": "blocked", "kind": "other" }));
    let working = c("B", json!({ "stage": "working", "state": "working" }));
    let asks = c("C", json!({ "stage": "asks", "state": "blocked", "kind": "question" }));
    assert_eq!(mark_of(&other, at), "A claude … waits for someone else");
    let a = attempts_shown(&[other.clone(), working], at);
    assert_eq!((a.state, a.kind), ("blocked", Some("other")));
    let a = attempts_shown(&[other, asks], at);
    assert_eq!((a.state, a.kind), ("blocked", Some("question")), "one that needs you wins");
}
