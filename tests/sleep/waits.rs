//! The other waits an agent sleeps in: a chat-only task waiting for your next message, work waiting for your yes (its
//! merge needs no agent), a task delegated again to go on after another (the end of that one wakes it). And a
//! sleeping task archived and restored is woken by a reply as before.
use crate::common;
use common::*;
use serde_json::json;
use std::path::Path;
use sw::json::*;

fn asleep(w: &World, id: &str) {
    super::rest_for(w, super::HOUR + 60000);
    assert!(task(id).b("asleep"), "{:?}", task(id));
}
fn args_of(w: &World, t: &Obj) -> Vec<String> { agent_of(w, t.at("link").s("pane")).arr("args").iter().map(text).collect() }
fn resumed(w: &World, t: &Obj) -> bool { let a = args_of(w, t); a.iter().position(|x| x == "--resume").map(|i| a[i + 1] == "s1").unwrap_or(false) }

#[test]
fn a_chat_waiting_for_your_next_message_sleeps_and_your_message_wakes_it() {
    let w = world_with(Opts { repo: true, ..Default::default() });
    w.script(json!({ "worker": [{ "note": "Three options: A, B and C." }] }));
    let id = sw::actions::filing::add(&w.root, "Talk it through", sw::actions::filing::AddOpts { settings: vec![("chat.only".into(), json!(true))], ..Default::default() }).unwrap().t("id");
    delegate(&id);
    assert_eq!(settle(&id).s("stage"), "asks");
    super::saved(&id);
    asleep(&w, &id);
    w.script(json!({ "worker": [{ "status": "working" }] }));
    sw::actions::talk::reply(&id, "B, then.", "you").unwrap();
    let t = settle(&id);
    assert!(!t.b("asleep") && resumed(&w, &t), "{t:?}");
    assert!(prompts(&w, t.at("link").s("pane")).iter().any(|m| m.contains("B, then.")));
}

#[test]
fn work_waiting_for_your_yes_sleeps_and_merges_without_waking() {
    let w = world_with(Opts { repo: true, settings: json!({ "review.when": "never" }), ..Default::default() });
    let id = to_approval(&w, "Work");
    super::saved(&id);
    let wt = task(&id).t("worktree");
    asleep(&w, &id);
    sw::actions::finish_line::approve(&id, None, false).unwrap();
    let c = settle(&id);
    assert_eq!(c.s("stage"), "done", "{}", c.at("failure"));
    assert!(c.b("cleaned") && !c.b("asleep") && !Path::new(&wt).exists(), "{c:?}");
    assert!(w.state().arr("panes").iter().all(|p| !p.at("agent").is_object()), "no agent was started for it: {:?}", w.state().at("panes"));
}

#[test]
fn a_task_that_goes_on_after_another_sleeps_meanwhile_and_wakes_when_that_one_is_done() {
    let w = world_with(Opts { repo: true, ..Default::default() });
    let (id, _) = super::waiting(&w, "question");
    let first = w.add("Comes first");
    // delegated again to go on once the other is done: its agent from the round before is kept meanwhile
    sw::actions::start::delegate_with(&id, vec![], sw::after::Wait { after: Some(vec![first.clone()]), ..Default::default() }).unwrap();
    assert_eq!(task(&id).s("stage"), sw::after::STAGE);
    asleep(&w, &id);
    sw::store::tasks::update(&first, |t| { t.put("stage", "done"); Ok(sw::store::tasks::Change::Write) }).unwrap();
    w.script(json!({ "worker": [{ "status": "working" }] }));
    let _ = std::fs::remove_dir_all(sw::store::files::data_dir().join("stamps"));
    sw::housekeeping::housekeeping(&w.socket, sw::housekeeping::Force::Yes);
    let t = settle(&id);
    assert!(!t.b("asleep") && t.at("link").b("pane") && resumed(&w, &t), "{t:?}");
    assert_eq!(t.s("worktree"), task(&id).s("worktree"));
}

#[test]
fn archived_and_restored_a_reply_still_wakes_it() {
    let w = world_with(Opts { repo: true, ..Default::default() });
    let (id, _) = super::waiting(&w, "question");
    asleep(&w, &id);
    sw::actions::archive::archive(&id).unwrap();
    sw::actions::archive::restore(&id).unwrap();
    w.script(json!({ "worker": [{ "status": "working" }] }));
    sw::actions::talk::reply(&id, "Go on.", "you").unwrap();
    let t = settle(&id);
    assert!(!t.b("asleep") && resumed(&w, &t), "{t:?}");
}
