//! Your answer typed into the session of a task that waits for it is recorded as one given on the board: its
//! `answered` line by you and your words in `said-by.jsonl`. What the board, a coordinator or another session typed
//! there, and what only stands in a tool's output, is not.
use super::{at_work, pane};
use super::measures::journal;
use crate::common::{self, *};
use common::pilot::{in_pane, ok};
use serde_json::{json, Value};
use sw::json::*;

/// A task whose agent asked its question and stopped: it waits for you.
fn asking(w: &World) -> String {
    let (id, _) = at_work(w, false, 3);
    in_pane(w, task(&id).at("link").s("pane"));
    sw::clock::set(Some(sw::clock::now()));
    ok(&["report", &id, "--state", "blocked", "--motif", "regle-metier", "--msg", "Méta-analyse : quels items ?",
        "--question", "Quels items de la méta-analyse appliquer ?", "--suggest", "oui 1, 2, 3", "--pourquoi", "Les trois sont prêts."]);
    pane(w, &id, "done", true);
    in_pane(w, "");
    assert_eq!(task(&id).s("stage"), "asks");
    id
}
/// Claude Code's own hook, as a prompt goes into the agent's box.
fn hook(id: &str, prompt: &str) { hook_as(id, "tok", prompt) }
fn hook_as(id: &str, token: &str, prompt: &str) {
    sw::clock::advance(1_000);
    sw::typed_answer::prompt_typed(id, token, &json!({ "hook_event_name": "UserPromptSubmit", "session_id": task(id).s("session"), "prompt": prompt }));
}
fn said_by(id: &str) -> Vec<Value> { sw::store::files::read_lines(&sw::store::files::dir_of(id).join("said-by.jsonl")) }
/// Your words, as the workstation's méta-analyse reads them: the newest a person said that the board did not type.
fn your_reply(id: &str) -> Option<String> { said_by(id).into_iter().rev().find(|e| e.s("by") == "you" && !e.b("typed")).map(|e| e.t("head")) }
fn answered_by(id: &str) -> String { journal(id).into_iter().rev().find(|e| e.s("event") == "answered").map(|e| e.t("resolved_by")).unwrap_or_default() }

#[test]
fn your_answer_typed_in_the_session_is_recorded_as_given_on_the_board() {
    let w = world();
    let id = asking(&w);
    hook(&id, "oui 1, 2, 3");
    pane(&w, &id, "working", false);
    let t = task(&id);
    assert_eq!(t.s("stage"), "working");
    assert_eq!(answered_by(&id), "jean");
    assert_eq!(your_reply(&id).as_deref(), Some("oui 1, 2, 3"));
    assert!(t.at("answeredQuestion").b("answeredAt"), "{}", t.at("answeredQuestion"));
    // the conversation read back names it yours
    assert_eq!(sw::store::said_by::senders(&id).of(&[("oui 1, 2, 3", sw::clock::now())]), vec!["you"]);
}

#[test]
fn a_short_turn_herdr_did_not_see_start_is_still_your_answer() {
    let w = world();
    let id = asking(&w);
    hook(&id, "aucun");
    sw::clock::advance(5_000);
    pane(&w, &id, "done", true); // the turn already ended when herdr looked
    settle(&id);
    assert_eq!(answered_by(&id), "jean");
    assert_eq!(your_reply(&id).as_deref(), Some("aucun"));
}

#[test]
fn a_turn_herdr_never_saw_working_ended_by_the_agents_own_report_is_still_your_answer() {
    let w = world();
    let id = asking(&w);
    hook(&id, "oui 1, 2, 3");
    let file = w.base.join("conversation.jsonl");
    super::prompt(&file, sw::clock::now(), "oui 1, 2, 3");
    super::says(&file, sw::clock::now() + 500, "reçu");
    sw::clock::advance(2_000);
    super::reported(&id, &file); // its Stop hook, before herdr's reading
    settle(&id);
    assert_eq!(answered_by(&id), "jean");
    assert_eq!(your_reply(&id).as_deref(), Some("oui 1, 2, 3"));
    assert_ne!(task(&id).s("stage"), "asks");
}

#[test]
fn what_the_board_or_a_coordinator_typed_is_not_yours() {
    let w = world();
    // the board, on its own: the words it typed went in
    let id = asking(&w);
    sw::store::said_by::note_board(&id, "Go on with the plan.");
    hook(&id, "Go on with the plan.");
    pane(&w, &id, "working", false);
    assert_eq!((answered_by(&id), your_reply(&id)), ("stale".to_string(), None));
    // a longer text herdr pasted in: Claude Code frames it (`<pasted_content>`), and it is still the board's
    let id = asking(&w);
    let words = "The check failed.\n\nFix it, then report again.";
    sw::store::said_by::note_board(&id, words);
    hook(&id, &format!("<pasted_content id=\"4005\">\n{words}\n</pasted_content id=\"4005\">"));
    pane(&w, &id, "working", false);
    assert_eq!((answered_by(&id), your_reply(&id)), ("stale".to_string(), None));
    // a coordinator's `tell`: the board types it for the coordinator, and notes it as the coordinator's
    let id = asking(&w);
    sw::actions::talk::reply(&id, "oui 1, 2, 3", "coordinator").unwrap();
    hook(&id, &sw::actions::talk::jean_message("oui 1, 2, 3"));
    pane(&w, &id, "working", false);
    assert_eq!(your_reply(&id), None);
    assert_ne!(answered_by(&id), "jean");
}

#[test]
fn another_sessions_message_typed_in_the_pane_is_not_yours() {
    let w = world();
    for words in ["┌─ MESSAGE D UNE AUTRE SESSION ───\n│ De : agent du Mac\n└───\noui 1, 2, 3",
        "Another Claude session sent a message:\n<cross-session-message from=\"x\">oui 1, 2, 3</cross-session-message>"] {
        let id = asking(&w);
        hook(&id, words);
        pane(&w, &id, "working", false);
        assert_eq!((answered_by(&id), your_reply(&id)), ("stale".to_string(), None), "{words}");
    }
}

#[test]
fn words_in_a_tools_output_or_from_a_wrong_hook_are_not_yours() {
    let w = world();
    // only a prompt the hook saw go in counts: a tool's output never goes through it, whatever it says
    let id = asking(&w);
    let file = w.base.join("conversation.jsonl");
    super::line(&file, json!({ "type": "user", "timestamp": sw::clock::iso(sw::clock::now()), "message": { "role": "user", "content": [{ "type": "tool_result", "tool_use_id": "t1", "content": "oui 1, 2, 3" }] } }));
    sw::clock::advance(1_000);
    pane(&w, &id, "working", false);
    assert_eq!((answered_by(&id), your_reply(&id)), ("stale".to_string(), None));
    // a call without the launch's token, or for another event, notes nothing
    let id = asking(&w);
    hook_as(&id, "not-the-token", "oui 1, 2, 3");
    sw::typed_answer::prompt_typed(&id, "tok", &json!({ "hook_event_name": "PostToolUse", "session_id": task(&id).s("session"), "prompt": "oui 1, 2, 3" }));
    pane(&w, &id, "working", false);
    assert_eq!((answered_by(&id), your_reply(&id)), ("stale".to_string(), None));
}

#[test]
fn a_prompt_typed_before_the_question_was_asked_is_not_its_answer() {
    let w = world();
    let (id, _) = at_work(&w, false, 3);
    sw::clock::set(Some(sw::clock::now()));
    hook(&id, "and add a test");
    sw::clock::advance(1_000);
    in_pane(&w, task(&id).at("link").s("pane"));
    ok(&["report", &id, "--state", "blocked", "--motif", "regle-metier", "--msg", "Which one?", "--question", "Which one?", "--suggest", "The first.", "--pourquoi", "It is ready."]);
    pane(&w, &id, "done", true);
    in_pane(&w, "");
    pane(&w, &id, "working", false);
    assert_eq!((answered_by(&id), your_reply(&id)), ("stale".to_string(), None));
}

#[test]
fn the_hook_a_claude_code_agent_is_started_with_notes_each_prompt_but_its_reviewers_does_not() {
    let w = world();
    let hook = |role: &str| {
        let h = sw::agents::adapter::Hook { shim: "/b/herdr-projects".into(), id: "proj/1".into(), role: role.into(), token: "tok".into(), round: 1, dir: w.base.clone(), trusted: vec![] };
        sw::agents::adapter::hook_args("claude", &h).unwrap();
        serde_json::from_str::<Value>(&std::fs::read_to_string(w.base.join(format!("hook-{role}.json"))).unwrap()).unwrap()
    };
    let command = hook("agent").at("hooks").arr("UserPromptSubmit")[0].at("hooks")[0].t("command");
    assert!(command.contains("prompt-typed --id") && command.contains("tok"), "{command}");
    assert!(!hook("reviewer").at("hooks").has("UserPromptSubmit"));
}
