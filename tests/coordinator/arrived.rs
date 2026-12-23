//! Which prompt in a saved conversation is the message that was typed in: its whole words, not the same letters in another
//! message; one prompt for one message; also where it is written in another conversation than the one herdr names.
use crate::common;
use common::*;
use serde_json::json;
use sw::coordinator::{arrive::{self, Arrival}, co::Co, pump::tick, requests::send, state};
use sw::json::*;
use super::coord_world;
use super::ended::{drain, co, exits, get, id_of, prompts, say, starts, steps};

/// What it reads is written in another conversation of its folder than the one herdr names (a fork of it, say).
fn elsewhere(w: &World, words: &str) -> std::path::PathBuf {
    let c = get(w);
    let known = sw::agents::adapter::transcript("claude", c.s("session"), &state::home(&co(w))).unwrap();
    let other = known.with_file_name("0a1b2c3d-1111-4222-8333-444455556666.jsonl");
    let now = sw::clock::iso(sw::clock::now());
    let old = std::fs::read_to_string(&other).unwrap_or_default();
    std::fs::write(&other, format!("{old}{}\n{}\n", json!({ "type": "user", "message": { "role": "user", "content": words }, "timestamp": now }), json!({ "type": "assistant", "uuid": "x", "message": { "id": "msg_x", "role": "assistant", "content": [{ "type": "text", "text": "Done." }], "stop_reason": "end_turn" }, "timestamp": now }))).unwrap();
    other
}

#[test]
fn a_message_read_in_another_conversation_of_its_folder_arrived_and_is_never_typed_again() {
    let w = coord_world();
    sw::store::repos::repo_of(&w.root).unwrap(); // the board knows the repo
    let repo = Co::project(&w.socket, "proj");
    steps(&w, json!([{ "said": "Hello." }, {}, {}, { "said": "Later." }]));
    let tell = |t: &str| send(&w.root, t, false, "", &repo).unwrap();
    let here = || state::get(&repo).unwrap_or_default();
    tell("hello"); drain();
    for words in ["ORDER TO DO ONCE", "ok"] {
        let c = tell(words); drain();
        // Its conversation as the board knows it holds nothing of it.
        assert!(matches!(arrive::arrival(&repo, &id_of(&c)), Arrival::Waits(_)), "{words}");
        let known = sw::agents::adapter::transcript("claude", here().s("session"), &state::home(&repo)).unwrap();
        let other = known.with_file_name("0a1b2c3d-1111-4222-8333-444455556666.jsonl");
        let line = json!({ "type": "user", "message": { "role": "user", "content": words }, "timestamp": sw::clock::iso(sw::clock::now()) });
        let was = std::fs::read_to_string(&other).unwrap_or_default();
        std::fs::write(&other, format!("{was}{line}\n")).unwrap();
        arrive::look(&repo, &sw::herdr::Herdr::new(Some(w.socket.clone())));
        assert_eq!(arrive::told(&repo, &c, 0).unwrap(), "sent to the proj coordinator", "{words}");
    }
    sw::clock::advance(4 * 60_000);
    tick(&repo); drain();
    assert!(!here().b("error"), "{}", here().s("error"));
    exits(&w);
    tell("after"); drain();
    assert_eq!(prompts(&w), vec!["after"], "nothing it had read is typed again");
}

#[test]
fn the_same_letters_in_another_message_are_not_its_words() {
    for (first, second) in [("look at the open tasks", "ok"), ("oui", "oui"), ("Do this:\nok then\nand that", "ok")] {
        let w = coord_world();
        steps(&w, json!([{ "said": "ok, looking." }]));
        say(&w, first); drain();
        // It ends before it reads the second.
        steps(&w, json!([{ "exit": true }, { "said": "Read." }]));
        let c = say(&w, second);
        assert!(!matches!(arrive::arrival(&co(&w), &id_of(&c)), Arrival::Arrived));
        drain();
        assert_eq!(starts(&w).len(), 2, "{first:?} then {second:?}");
        assert_eq!(prompts(&w), vec![second], "{first:?} then {second:?}");
        assert_eq!(arrive::arrival(&co(&w), &id_of(&c)), Arrival::Arrived);
    }
}

#[test]
fn a_repeated_message_needs_a_prompt_of_its_own_and_two_left_in_one_box_go_in_as_one() {
    let w = coord_world();
    steps(&w, json!([{ "said": "Hello." }, {}, {}]));
    say(&w, "hello"); drain();
    let a = say(&w, "oui"); drain();
    let b = say(&w, "oui"); drain();
    elsewhere(&w, "oui");
    let api = sw::herdr::Herdr::new(Some(w.socket.clone()));
    arrive::look(&co(&w), &api);
    assert_eq!(arrive::arrival(&co(&w), &id_of(&a)), Arrival::Arrived);
    assert!(matches!(arrive::arrival(&co(&w), &id_of(&b)), Arrival::Waits(_)), "one prompt is one message");
    arrive::look(&co(&w), &api);
    assert!(matches!(arrive::arrival(&co(&w), &id_of(&b)), Arrival::Waits(_)), "also when asked again");
    elsewhere(&w, "oui\nAND MORE");
    arrive::look(&co(&w), &api);
    assert_eq!(arrive::arrival(&co(&w), &id_of(&b)), Arrival::Arrived);
}

#[test]
fn two_prompts_of_one_millisecond_are_two() {
    let w = coord_world();
    sw::clock::set(Some(sw::clock::now()));
    steps(&w, json!([{ "said": "a" }, { "said": "b" }, { "said": "c" }]));
    for t in ["hello", "again", "again"] {
        let c = say(&w, t); drain();
        assert_eq!(arrive::arrival(&co(&w), &id_of(&c)), Arrival::Arrived, "{t}");
    }
    sw::clock::set(None);
}
