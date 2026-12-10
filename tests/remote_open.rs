//! Inspect another machine's task and, on request, attach to its agent in the current terminal.
//! The remote door also focuses and zooms its agent when requested. Older remote replies still allow attaching.
use crate::common;
use crate::far;
use common::board::{open, Board};
use common::*;
use far::Far;
use serde_json::{json, Value};
use sw::board::job;
use sw::board::update::{update, Effect, Event};
use sw::json::*;

fn set_herdr(on: bool) { if on { unsafe { std::env::set_var("HERDR_ENV", "1") } } else { unsafe { std::env::remove_var("HERDR_ENV") } } }
fn theirs() -> Value { let now = sw::clock::now(); json!({ "id": "far/1", "title": "Theirs", "stage": "working", "state": "working", "agent": "claude", "app": "claude", "msg": "", "note": "", "at": now, "created": now, "link": { "pane": "w1:p1" }, "snap": { "folder": "~/far" } }) }
/// A board that sees vm-a's tasks, on its one task.
fn board_on_theirs(w: &World) -> Board {
    let mut b = open(&w.root, 34);
    update(&mut b.s, Event::Machines(sw::remote::machines()));
    update(&mut b.s, Event::Remote { label: "vm-a".into(), answer: Ok(json!({ "host": "vm-a", "version": "0.2.0", "tasks": [theirs()] })) });
    b.press(&["alt+m"]);
    b.s.sel = "vm-a:far/1".into(); b.load();
    b
}
fn agent(b: &mut Board) -> Vec<String> {
    let fx = b.hold("alt+o");
    opened(b, fx)
}
fn opened(b: &mut Board, mut fx: Vec<Effect>) -> Vec<String> {
    let mut went = vec![];
    while let Some(e) = fx.pop() {
        match e {
            Effect::Run(j) => { let d = job::run(j); fx.extend(update(&mut b.s, Event::Done(d))); }
            Effect::Attach { args, .. } => went.push(args.last().cloned().unwrap_or_default()),
            _ => {}
        }
    }
    went
}
fn last_remote_action(far: &Far) -> Value { far.asked().into_iter().filter(|a| a.1 == "do").last().map(|a| a.2).unwrap_or(Value::Null) }

#[test]
fn click_and_enter_show_remote_details_and_the_secondary_button_attaches_without_focusing_remotely() {
    let w = world_with(Opts { repo: true, settings: json!({ "board.machines": "vm-a" }), ..Default::default() });
    let far = Far::new(&w.base);
    far.answers("vm-a", "do.reopen", &json!({ "ok": true, "pane": "w3:p2", "workspace": "w3", "hasAgent": true }));
    set_herdr(true);
    let mut b = board_on_theirs(&w);
    b.lines();
    let row = b.s.list_ids.iter().position(|id| id == "vm-a:far/1").unwrap();
    let y = (b.s.list_at.unwrap().0 + row) as u16;
    let click = update(&mut b.s, Event::Click { x: 9, y });
    assert!(opened(&mut b, click).is_empty());
    assert!(b.s.full && b.s.reply && b.s.reply_id == "vm-a:far/1");
    b.press(&["esc", "enter"]);
    assert!(b.s.full);
    assert!(!far.asked().iter().any(|x| x.1 == "do"));
    b.lines();
    let hit = b.s.bar_hits.iter().find(|h| h.3 == sw::board::keys::K::Open).unwrap();
    let (x, y) = (hit.1 as u16, hit.0 as u16);
    let button = update(&mut b.s, Event::Click { x, y });
    assert!(opened(&mut b, button)[0].ends_with("herdr agent attach w3:p2"));
    let asked = last_remote_action(&far);
    assert_eq!((asked.s("action"), asked.s("id"), asked.at("focus")), ("reopen", "far/1", &json!(false)));
    assert!(!b.closed && b.s.full && b.s.sel == "vm-a:far/1");
    far.answers("vm-a", "do.reopen", &json!({ "ok": true, "pane": "w3:p2", "workspace": "w3", "hasAgent": false }));
    assert!(agent(&mut b).is_empty());
    assert!(b.s.msg.contains("its agent has exited"), "{}", b.s.msg);
    far.answers("vm-a", "do.reopen", &json!({ "ok": false, "msg": "vm-a: no such pane" }));
    assert!(agent(&mut b).is_empty());
    assert_eq!(b.s.msg, "vm-a: no such pane");
    far.answers("vm-a", "do.reopen", &json!({ "ok": true, "pane": "w3:p2", "hasAgent": true }));
    set_herdr(false);
    let mut b = board_on_theirs(&w);
    let went = agent(&mut b);
    assert_eq!(last_remote_action(&far).at("focus"), &json!(false));
    assert_eq!(went.len(), 1);
    assert!(went[0].ends_with("herdr agent attach w3:p2"), "{went:?}");
}

#[test]
fn the_machine_asked_to_reopen_a_task_puts_its_agent_in_front_in_its_own_herdr_only_when_asked_to() {
    let w = world_with(Opts { repo: true, settings: json!({ "review.when": "never" }), ..Default::default() });
    w.script(json!({ "worker": [{ "status": "working", "screen": "● Editing greet.sh\n" }] }));
    let id = w.add("Add a greeting");
    delegate(&id); settle(&id);
    let pane = task(&id).at("link").t("pane");
    let focus = |w: &World| -> Vec<String> { w.state().arr("focus").iter().map(text).collect() };
    let before = focus(&w).len();
    // Asked for the pane only (outside herdr, an older board): nothing moves here.
    let a = sw::remote::door("do", &json!({ "action": "reopen", "id": id })).unwrap();
    assert!(a.b("ok") && a.b("hasAgent")); assert_eq!(a.s("pane"), pane); assert!(!a.b("focused"));
    assert_eq!(focus(&w).len(), before);
    // Asked to put it in front: this machine's herdr goes to the agent, as Enter on this machine's board does.
    let a = sw::remote::door("do", &json!({ "action": "reopen", "id": id, "focus": true })).unwrap();
    assert!(a.b("ok") && a.b("focused"), "{a}");
    assert_eq!(focus(&w)[before..].to_vec(), vec![format!("agent {pane}"), format!("pane {pane}")]);
}

#[test]
fn reopened_remote_detail_keeps_the_active_question_above_ci() {
    let w = world_with(Opts { repo: true, settings: json!({ "board.machines": "vm-a" }), ..Default::default() });
    let far = Far::new(&w.base);
    far.answers("vm-a", "do.pr-details", &json!({"ok": true, "state": "MERGED"}));
    let mut b = board_on_theirs(&w);
    for merged in [json!({}), json!({"prMerged": true}), json!({"prState": "merged"})] {
        let mut t = theirs();
        let question = "Quel choix faire ?";
        for (key, value) in obj(json!({
            "chatOnly": true, "stage": "asks", "state": "blocked", "kind": "question",
            "msg": question, "note": question, "summary": "Les deux options ont été comparées.",
            "question": { "msg": question, "text": "Quel choix faire ?\nVoici la dernière ligne." },
            "suggest": { "msg": question, "text": "Garder le rapport." },
            "pr": "https://github.com/o/r/pull/7"
        })).into_iter().chain(obj(merged)) { t[key] = value; }
        update(&mut b.s, Event::Remote { label: "vm-a".into(), answer: Ok(json!({"tasks": [t]})) });
        b.press(&["enter"]);
        let screen = b.text();
        let ci = screen.find("GitHub CI").unwrap();
        for part in ["Quel choix faire ?", "Voici la dernière ligne.", "Les deux options ont été comparées.", "Garder le rapport."] {
            assert!(screen.find(part).is_some_and(|at| at < ci), "{part}:\n{screen}");
        }
        assert!(b.s.reply && b.s.reply_id == "vm-a:far/1");
        b.press(&["esc"]);
    }
}

#[test]
fn a_slash_word_in_a_remote_detail_reply_goes_in_jeans_envelope() {
    let w = world_with(Opts { repo: true, settings: json!({ "board.machines": "vm-a" }), ..Default::default() });
    let far = Far::new(&w.base);
    far.answers("vm-a", "do.tell", &json!({"ok": true, "msg": "Sent"}));
    let mut b = board_on_theirs(&w);
    b.press(&["enter"]);
    for (typed, wire) in [
        ("/docs peux-tu expliquer le ticket ?", "Message de Jean :\n> /docs peux-tu expliquer le ticket ?"),
        ("/compact", "/compact")
    ] {
        b.typed(typed);
        b.press(&["enter"]);
        assert_eq!(last_remote_action(&far).s("text"), wire);
    }
}
