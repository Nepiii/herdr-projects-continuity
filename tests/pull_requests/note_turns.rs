//! Which closing note is a pull request's description when turns came between it and the report (finish/work_note.rs):
//! the work's own note whatever started since; never a question, a plan, or a note of merged work or of an earlier
//! conversation, and then `details` says why.
use super::body::{body, pr_world, work, NOTE};
use crate::common;
use common::*;
use serde_json::{json, Value};
use sw::actions::{filing, finish_line, talk};
use sw::json::*;
use sw::store::files::dir_of;

/// The pull request's own words, without the board's `Task:` line.
pub fn said(w: &World) -> String { body(w).replace("\n\nTask: PRJ-1 (proj/1)", "") }
pub fn why(id: &str) -> String { finish_line::details(id).unwrap().t("noteNotUsed") }
/// A turn that ends with this note and no report.
pub fn rests(note: &str) -> Value { work(1, json!({ "note": note, "ready": false })) }
/// A turn that reports the work finished and leaves the note as it is.
pub fn reports(n: i64, msg: &str) -> Value { work(n, json!({ "note": null, "ready": true, "readyMsg": msg })) }
pub fn begun(w: &World, title: &str) -> String { let id = w.add(title); delegate(&id); settle(&id); assert!(w.gh.log.borrow().is_empty()); id }
pub fn approval(id: &str) { assert_eq!(settle(id).s("stage"), "approval", "{}", task(id).at("failure")); }
pub fn report(id: &str, state: &str, more: filing::Report) { filing::report(id, filing::Report { state: state.into(), own: "agent", ..more }).unwrap_or_else(|e| panic!("{}", e.msg)); }
pub fn asks(id: &str, words: &str) { report(id, "blocked", filing::Report { motif: Some("regle-metier".into()), msg: words.into(), ..Default::default() }); }
/// A turn its own program starts (a command of its own that ended), up to where it does `then` and stops.
pub fn own_turn(w: &World, id: &str, then: impl FnOnce()) {
    let pane = task(id).at("link").t("pane");
    sw::clock::advance(60_000);
    let was = task(id).i("armedAt");
    set_status(w, &pane, "working");
    assert!(task(id).i("armedAt") > was, "a new turn");
    then();
    w.patch(|s| { let seq = s.i("seq") + 1; for p in s["panes"].as_array_mut().unwrap() { if p.s("pane_id") == pane { p["agent"]["completion"] = json!(seq); } } });
    set_status(w, &pane, "done");
    settle(id);
}

#[test]
fn a_note_written_before_the_turns_its_own_commands_started_is_the_description() {
    let w = pr_world(json!([rests(NOTE)]));
    let id = begun(&w, "Commande en arrière-plan");
    own_turn(&w, &id, || {});
    own_turn(&w, &id, || report(&id, "ready", filing::Report { msg: "Fait.".into(), ..Default::default() }));
    approval(&id);
    assert_eq!(said(&w), NOTE);
    assert_eq!(why(&id), "");
}

#[test]
fn a_note_written_before_a_wake_the_agent_asked_for_is_the_description() {
    let w = pr_world(json!([rests(NOTE), reports(2, "Fait.")]));
    let id = begun(&w, "Réveil");
    report(&id, "working", filing::Report { eta: Some(json!(2)), ..Default::default() });
    sw::clock::advance(121_000);
    sw::keeper::tick_once(&w.socket, false);
    approval(&id);
    assert_eq!(prompts(&w, task(&id).at("link").s("pane")).len(), 2, "woken once");
    assert_eq!(said(&w), NOTE);
}

#[test]
fn a_note_written_before_a_message_is_the_description() {
    let w = pr_world(json!([rests(NOTE), reports(2, "Fait.")]));
    let id = begun(&w, "Message");
    sw::clock::advance(5000);
    talk::tell(&id, "La CI est verte.", false).unwrap();
    approval(&id);
    assert_eq!(said(&w), NOTE);
}

#[test]
fn a_question_that_was_answered_is_not_the_description_whatever_turns_follow_and_details_says_why() {
    let w = pr_world(json!([{ "note": "Demande : 2026-12-27 09:15, à confirmer\nBleu ou vert ?" }, work(1, json!({ "note": null, "ready": false }))]));
    let id = begun(&w, "Couleur");
    assert_eq!(task(&id).s("stage"), "asks");
    sw::clock::advance(5000);
    talk::tell(&id, "Vert.", false).unwrap();
    settle(&id);
    own_turn(&w, &id, || report(&id, "ready", filing::Report { msg: "Vert.".into(), ..Default::default() }));
    approval(&id);
    assert_eq!(said(&w), "Vert.", "and no `Demande :` line is made up");
    assert!(why(&id).contains("a question"), "{}", why(&id));
}

#[test]
fn a_question_written_a_turn_before_it_was_asked_is_not_the_description() {
    let w = pr_world(json!([rests("J'hésite.\nBleu ou vert ?"), reports(2, "Vert.")]));
    let id = begun(&w, "Question tardive");
    own_turn(&w, &id, || asks(&id, "Bleu ou vert ?"));
    talk::tell(&id, "Vert.", false).unwrap();
    approval(&id);
    assert_eq!(said(&w), "Vert.");
    assert!(why(&id).contains("a question"), "{}", why(&id));
}

#[test]
fn the_work_s_note_stays_the_description_when_a_later_turn_asked_something_else() {
    let w = pr_world(json!([rests(NOTE), reports(2, "Fait.")]));
    let id = begun(&w, "Question après la note");
    own_turn(&w, &id, || asks(&id, "Je peux finir ?"));
    talk::tell(&id, "Oui.", false).unwrap();
    approval(&id);
    assert_eq!(said(&w), NOTE);
}

#[test]
fn a_question_answered_before_its_stop_was_seen_is_not_the_description() {
    let w = pr_world(json!([{ "status": "working" }, reports(2, "Vert.")]));
    let id = begun(&w, "Réponse rapide");
    leaves_note(&id, "Bleu ou vert ?");
    asks(&id, "Bleu ou vert ?");
    // At rest in herdr, and no hook has looked yet.
    w.patch(|s| for p in s["panes"].as_array_mut().unwrap() { if p.at("agent").is_object() { p["agent"]["status"] = json!("done"); } });
    sw::clock::advance(5000);
    talk::tell(&id, "Vert.", false).unwrap();
    approval(&id);
    assert_eq!(said(&w), "Vert.");
}

#[test]
fn a_note_written_again_after_the_answer_is_the_description() {
    let w = pr_world(json!([{ "note": "Bleu ou vert ?" }, rests(NOTE)]));
    let id = begun(&w, "Réécrite");
    sw::clock::advance(5000);
    talk::tell(&id, "Vert.", false).unwrap();
    settle(&id);
    own_turn(&w, &id, || report(&id, "ready", filing::Report { msg: "Fait.".into(), ..Default::default() }));
    approval(&id);
    assert_eq!(said(&w), NOTE);
    assert_eq!(why(&id), "");
}

#[test]
fn the_note_of_merged_work_whose_worktree_is_kept_is_not_the_next_round_s() {
    let w = world_with(Opts { repo: true, origin: true, settings: json!({ "review.when": "never", "workspace.cleanup": false }), ..Default::default() });
    w.script(json!({ "worker": [work(1, json!({ "note": NOTE })), reports(2, "La suite.")] }));
    let id = to_approval(&w, "Deux fusions");
    finish_line::approve(&id, None, false).unwrap();
    assert_eq!(settle(&id).s("stage"), "done", "{}", task(&id).at("failure"));
    assert!(dir_of(&id).join("closing-note.md").exists() && !task(&id).b("prText"));
    sw::clock::advance(5000);
    talk::reply(&id, "Encore un point.", sw::status_words::who::YOU).unwrap();
    settle(&id);
    assert_eq!(task(&id).at("prText"), &json!({ "text": "La suite.", "note": false }), "{:?}", task(&id));
    assert!(why(&id).contains("merged already"), "{}", why(&id));
}

#[test]
fn the_note_of_an_earlier_conversation_is_not_the_description() {
    let w = pr_world(json!([rests(NOTE), reports(2, "Repris de zéro.")]));
    let id = begun(&w, "Nouvelle conversation");
    sw::clock::advance(5000);
    talk::stop(&id).unwrap();
    sw::actions::start::delegate_with(&id, vec![], sw::after::Wait { fresh: true, ..Default::default() }).unwrap();
    approval(&id);
    assert_eq!(said(&w), "Repris de zéro.");
    assert!(why(&id).contains("earlier conversation"), "{}", why(&id));
}

#[test]
fn an_empty_note_is_told_in_details_and_the_report_s_message_is_used() {
    let w = pr_world(json!([work(1, json!({ "note": " \n", "readyMsg": "Fait." }))]));
    let id = to_approval(&w, "Note vide");
    assert_eq!(said(&w), "Fait.");
    assert_eq!(why(&id), "it is empty");
}

#[test]
fn a_plan_s_note_is_not_the_description_of_the_work_built_from_it() {
    let w = pr_world(json!([{ "plan": "# Plan\n\n1. Add f.txt.\n", "note": "Le plan est écrit." }, reports(1, "Construit.")]));
    unsafe { std::env::set_var("HERDR_PROJECTS_SANDBOX", "bwrap") };
    w.patch(|s| s["pids"] = json!(true));
    let id = w.add("Avec un plan");
    delegate_with(&id, json!({ "plan.approve": "you", "worker.agent": "codex" }));
    assert_eq!(settle(&id).s("stage"), "plan", "{}", task(&id).at("failure"));
    sw::clock::advance(5000);
    finish_line::approve(&id, None, false).unwrap();
    approval(&id);
    assert_eq!(said(&w), "Construit.");
    assert!(why(&id).contains("for the plan"), "{}", why(&id));
}

#[test]
fn the_note_of_an_agent_another_one_took_over_from_is_not_the_description() {
    let w = pr_world(json!([{ "status": "working", "then": { "ends": "claude-usage-limit-made" } }, reports(1, "Repris.")]));
    for (k, v) in [("HERDR_PROJECTS_RETRY_MS", "30"), ("HERDR_PROJECTS_ENDED_MS", "0"), ("HERDR_PROJECTS_QUIET_MS", "60")] { unsafe { std::env::set_var(k, v) }; }
    w.patch(|s| s["pids"] = json!(true));
    let id = w.add("Relais");
    delegate_with(&id, json!({ "worker.fallback": ["codex"] }));
    settle(&id);
    leaves_note(&id, NOTE);
    w.go_on(&task(&id));
    approval(&id);
    assert_eq!(task(&id).s("agent"), "codex");
    assert_eq!(said(&w), "Repris.");
    assert!(why(&id).contains("earlier conversation"), "{}", why(&id));
}

#[test]
fn what_was_said_in_a_chat_is_not_the_description_of_the_work_it_became() {
    let w = pr_world(json!([rests("On en a parlé."), reports(1, "Construit.")]));
    let id = w.add("Discussion");
    delegate_with(&id, json!({ "chat.only": true }));
    settle(&id);
    assert_eq!(read(&dir_of(&id).join("closing-note.md")), "On en a parlé.");
    sw::clock::advance(5000);
    talk::stop(&id).unwrap();
    delegate_with(&id, json!({ "chat.only": false }));
    approval(&id);
    assert_eq!(said(&w), "Construit.");
    assert!(why(&id).contains("another kind"), "{}", why(&id));
}

#[test]
fn a_note_that_is_the_description_already_has_no_reason_in_details() {
    let w = pr_world(json!([work(1, json!({ "note": NOTE })), reports(2, "Encore.")]));
    let id = to_approval(&w, "Gardée");
    sw::store::tasks::patch(&id, |t| sw::delegate::fresh::mark(t, "asked for", false)).unwrap();
    sw::clock::advance(5000);
    talk::tell(&id, "Encore un point.", false).unwrap();
    approval(&id);
    assert_eq!((said(&w), task(&id).at("prText").b("note")), (NOTE.to_string(), true));
    assert_eq!(why(&id), "");
}
