//! The board's own half of the guard on a coordinator's messages (coordinator/held.rs): what it shows of a coordinator
//! leaves out a message held back, it types the order in (without the held words), and a stopped coordinator stays stopped.
use crate::common;
use common::*;
use common::pilot::cli;
use serde_json::{json, Value};
use super::coordinator_guard::DEMO_129;
use sw::coordinator::ask_guard::{asks_board_action, turn_end};
use sw::json::*;

fn coord_world() -> World { // its fake program runs no hook
    let w = world_with(Opts { repo: true, settings: json!({ "coordinator.agent": "claude", "review.when": "never" }), ..Default::default() });
    let home = w.base.join("home-coord");
    std::fs::create_dir_all(&home).unwrap();
    unsafe { std::env::set_var("HERDR_PROJECTS_COORDINATOR_DIR", &home) };
    unsafe { std::env::remove_var("HERDR_PROJECTS_HANDLED_MS") };
    w
}
fn drain() { flush(); sw::runner::drain_jobs(&|job, id, extra| { sw::jobs::run_job(job, id, extra); flush(); }); }
fn prompts(w: &World) -> Vec<String> { w.state().arr("panes").iter().find(|p| p.at("agent").is_object()).map(|p| p.at("agent").arr("prompts").iter().map(text).collect()).unwrap_or_default() }
fn beat(w: &World) {
    let _ = std::fs::remove_file(sw::store::marks::stamp_file("coordinator-held-default"));
    let _ = std::fs::remove_file(sw::store::marks::stamp_file("coordinator-default"));
    w.patch(|s| { for p in s["panes"].as_array_mut().unwrap() { if p.at("agent").is_object() { p["agent"]["status"] = json!("idle"); } } });
    sw::coordinator::pump::tick(&w.socket); drain();
}

#[test]
fn the_board_never_shows_a_held_message_of_a_coordinator_without_the_hook_and_types_the_order_in_at_most_three_turns_in_a_row() {
    let w = coord_world();
    cli(&["set", "approve.coordinator", "yes"]).unwrap();
    // A coordinator with no Stop hook (another program, or one started before the guard) asks again and again.
    w.script(json!({ "coordinator": [{ "said": DEMO_129 }, { "said": DEMO_129 }, { "said": DEMO_129 }, { "said": DEMO_129 }, { "said": DEMO_129 }] }));
    sw::coordinator::requests::send(&w.root, "Où en est DEMO-129 ?", false, "", &w.socket).unwrap(); drain();
    let v = sw::coordinator::look::look(&w.socket);
    assert_eq!(v.said, "", "its last message is not shown");
    assert!(v.held && v.unseen.is_empty() && v.asks.is_empty(), "{v:?}");
    assert!(!v.talk.iter().any(|m| !m.you && m.text.contains("Ctrl+R")), "nor anywhere in its conversation: {:?}", v.talk);
    assert_eq!(sw::coordinator::look::summary(&w.socket).s("said"), "", "nor in coordinator status");
    // The board types the order in: once per turn, three turns in a row, then it stops; the message stays held back.
    for _ in 0..6 { beat(&w); }
    let told: Vec<String> = prompts(&w).into_iter().filter(|p| p.starts_with("Board: Held back by the board")).collect();
    assert_eq!(told.len(), sw::coordinator::held::MOST as usize, "{:?}", prompts(&w));
    assert!(told[0].contains("Do it yourself now") && !told[0].to_lowercase().contains("ctrl+r de ta part"));
    assert_eq!(sw::coordinator::look::look(&w.socket).said, "");
    // Its order stands under the board's name in the chat, never as the human's words.
    assert!(sw::coordinator::look::look(&w.socket).sent.is_empty());
}

#[test]
fn under_no_the_board_shows_the_coordinator_as_before_and_sends_nothing() {
    let w = coord_world();
    w.script(json!({ "coordinator": [{ "said": DEMO_129 }] }));
    sw::coordinator::requests::send(&w.root, "Où en est DEMO-129 ?", false, "", &w.socket).unwrap(); drain();
    let v = sw::coordinator::look::look(&w.socket);
    assert!(v.said.contains("Tu fais Ctrl+R sur DEMO-129 ?") && !v.held, "{v:?}");
    for _ in 0..2 { beat(&w); }
    assert!(!prompts(&w).iter().any(|p| p.starts_with("Board: Held back")));
}

#[test]
fn the_hooks_word_back_and_the_held_message_are_left_out_of_the_conversation_shown() {
    let _w = world();
    let said = |you: bool, text: &str| sw::agents::talk::Said { you, text: text.into(), at: 0 };
    let feedback = format!("Stop hook feedback:\n{}", sw::coordinator::ask_guard::words(Some("il faut un ctrl+r de ta part")));
    let talk = vec![said(true, "Où en est DEMO-129 ?"), said(false, DEMO_129), said(true, &feedback), said(false, "J'ai relancé DEMO-129.")];
    let (shown, held) = sw::coordinator::held::shown(talk.clone(), true, false);
    assert_eq!(shown.iter().map(|m| m.text.as_str()).collect::<Vec<_>>(), vec!["Où en est DEMO-129 ?", "J'ai relancé DEMO-129."]);
    assert!(!held, "its newest message is the one it wrote after");
    assert_eq!(sw::coordinator::held::shown(talk[..2].to_vec(), true, false).1, true);
    assert_eq!(sw::coordinator::held::shown(talk.clone(), false, false).0.len(), 4, "under no, as before");
}

/// Review round 2: the whole family of held messages, for the three faults that have a sure fix.
pub(super) const FAMILY: [&str; 6] = [
    DEMO_129,
    "Il faut un Ctrl+R de ta part.",
    "Tu fais Ctrl+R sur DEMO-129 ?",
    "Ensuite, sélectionne DEMO-108 et approuve-la.",
    "Réessaie DEMO-129.",
    "Lance `herdr-projects retry DEMO-129` dans ton terminal.",
];

#[test]
fn the_order_the_board_types_in_never_repeats_a_sentence_it_held_back() {
    let _w = world();
    for m in FAMILY {
        let sentence = asks_board_action(m).expect(m);
        let order = sw::coordinator::held::order_text(&sentence);
        assert!(!order.to_lowercase().contains(&sentence), "{m}");
        for s in m.to_lowercase().split(['.', '?', '\n']).map(str::trim).filter(|s| s.len() > 12) { assert!(!order.to_lowercase().contains(s), "{s}"); }
    }
}

#[test]
fn the_hook_holds_back_the_same_message_every_time_however_often_it_comes() {
    let _w = world();
    for (k, m) in FAMILY.iter().enumerate() {
        let session = format!("s-every-{}-{k}", std::process::id());
        for n in 1..=8 { assert!(turn_end(&json!({ "session_id": session, "last_assistant_message": m }), true).is_some(), "{m}, time {n}"); }
        assert_eq!(turn_end(&json!({ "session_id": session, "last_assistant_message": "J'ai relancé DEMO-129." }), true), None);
    }
}

#[test]
fn a_stopped_coordinator_is_never_started_again_by_the_board_for_a_held_message() {
    let w = coord_world();
    cli(&["set", "approve.coordinator", "yes"]).unwrap();
    w.script(json!({ "coordinator": [{ "said": DEMO_129 }, { "said": DEMO_129 }] }));
    sw::coordinator::requests::send(&w.root, "Où en est DEMO-129 ?", false, "", &w.socket).unwrap(); drain();
    sw::coordinator::requests::stop(&w.socket).unwrap(); drain();
    let before = prompts(&w).len();
    for _ in 0..3 { beat(&w); }
    let c = sw::coordinator::state::get(&w.socket).unwrap();
    assert!(c.b("stopped"), "still stopped");
    assert!(!c.arr("queue").iter().any(|m| m.b("held")), "nothing queued for it");
    assert!(prompts(&w).len() <= before, "nothing typed in");
}

/// Review round 3: a stop (or any start, restart) the human asked for and not yet carried out is never undone.
#[test]
fn a_coordinator_with_a_stop_waiting_gets_nothing_from_the_board() {
    let w = coord_world();
    cli(&["set", "approve.coordinator", "yes"]).unwrap();
    w.script(json!({ "coordinator": [{ "said": "Bonjour." }] }));
    sw::coordinator::requests::send(&w.root, "Où en est DEMO-129 ?", false, "", &w.socket).unwrap(); drain();
    for want in ["stop", "restart", "new"] {
        let co: sw::coordinator::co::Co = (&w.socket).into();
        let _ = sw::coordinator::state::change(&co, |c| { c.put("want", json!({ "what": want, "at": 1 })); c.put("held", Value::Null); true });
        let c = sw::coordinator::state::get(&co).unwrap();
        for m in super::coordinator_held::FAMILY { sw::coordinator::held::tick(&co, &c, Some((format!("t-{want}"), m.to_string(), true)), true); }
        let c = sw::coordinator::state::get(&co).unwrap();
        assert!(!c.arr("queue").iter().any(|m| m.b("held")) && !c.at("held").is_object(), "{want}: nothing queued");
    }
}
