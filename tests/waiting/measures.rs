//! The journal of requests for the human, from the command and the board's own transitions.
use super::{at_work, pane};
use crate::common::{self, *};
use common::pilot::{in_pane, ok, refused};
use serde_json::{json, Value};
use sw::json::*;

pub(super) fn journal(id: &str) -> Vec<Value> {
    sw::store::files::read_lines(&sw::store::measures::file()).into_iter()
        .filter(|e| e.s("task") == id && ["asked", "answered"].contains(&e.s("event"))).collect()
}

#[test]
fn a_question_is_counted_once_and_its_reply_keeps_the_original_words_and_wait() {
    let w = world();
    let (id, _) = at_work(&w, false, 3);
    in_pane(&w, task(&id).at("link").s("pane"));
    sw::clock::set(Some(sw::clock::now()));
    let first = sw::clock::now();
    let question = "Où est le jeton ?";
    let context = format!("Contexte facultatif.\n{}", "é".repeat(300));
    for words in [question, "Quel jeton dois-je utiliser ?"] {
        ok(&["report", &id, "--state", "blocked", "--motif", "acces", "--msg", &context,
            "--question", words, "--suggest", "Vérifier le jeton du projet.", "--pourquoi", "L'accès dépend de ce jeton."]);
    }
    pane(&w, &id, "done", true);
    let asked = journal(&id);
    assert_eq!(asked.len(), 1);
    let e = &asked[0];
    assert_eq!((e.s("event"), e.s("at"), e.s("repo"), e.s("stage"), e.s("kind"), e.s("motif")),
        ("asked", sw::clock::iso(first).as_str(), task(&id).s("repo"), "asks", "auth", "acces"));
    assert_eq!(e.s("machine"), sw::remote::check::hostname());
    assert_eq!(e.s("question"), question);

    sw::clock::advance(17_900);
    sw::remote::door("do", &json!({"action": "tell", "id": id, "by": "you", "text": "Access is ready."})).unwrap();
    let events = journal(&id);
    assert_eq!(events.len(), 2, "{events:?}");
    let e = &events[1];
    assert_eq!((e.s("event"), e.s("resolved_by"), e.i("wait_seconds"), e.s("question")),
        ("answered", "jean", 17, asked[0].s("question")));
}

#[test]
fn approval_failure_agent_resume_and_dropped_waits_keep_their_own_resolution() {
    let w = world();
    let id = to_approval(&w, "A change ready to land");
    ok(&["set", "approve.coordinator", "yes"]);
    sw::remote::door("do", &json!({"action": "approve", "id": id, "by": "coordinator"})).unwrap();
    let events = journal(&id);
    assert_eq!(events.iter().map(|e| e.s("stage")).collect::<Vec<_>>(), ["approval", "approval"]);
    assert_eq!(events[1].s("resolved_by"), "coordinator");

    let id = w.add("Failure archived by the human");
    ok(&["report", &id, "--state", "error", "--msg", "Check failed"]);
    ok(&["archive", &id]);
    let events = journal(&id);
    assert_eq!((events.len(), events[0].s("stage"), events[1].s("resolved_by")), (2, "failed", "stale"));

    let (id, _) = at_work(&w, false, 2);
    in_pane(&w, task(&id).at("link").s("pane"));
    ok(&["report", &id, "--state", "blocked", "--motif", "client", "--msg", "Can the client answer?", "--question", "May I continue?", "--suggest", "Yes, continue.", "--pourquoi", "The work is ready for a decision."]);
    ready(&id);
    ok(&["report", &id, "--state", "blocked", "--motif", "irreversible", "--msg", "May I continue?", "--question", "May I continue?", "--suggest", "Yes, continue.", "--pourquoi", "The work is ready for a decision."]);
    ok(&["report", &id, "--state", "dropped", "--msg", "It was already fixed."]);
    let events = journal(&id);
    assert_eq!(events.len(), 4, "{events:?}");
    assert_eq!((events[1].s("resolved_by"), events[3].s("resolved_by")), ("agent", "stale"));
}

#[test]
fn the_hook_measures_a_native_dialog_and_ignores_repeated_readings() {
    let w = world();
    let (id, _) = at_work(&w, false, 1);
    sw::clock::set(Some(sw::clock::now()));
    pane(&w, &id, "blocked", false);
    pane(&w, &id, "blocked", false);
    sw::keeper::tick_once(&w.socket, false);
    assert_eq!(journal(&id).len(), 1);
    sw::clock::advance(8_000);
    pane(&w, &id, "working", false);
    let events = journal(&id);
    assert_eq!(events.len(), 2, "{events:?}");
    assert_eq!((events[0].s("stage"), events[0].s("event"), events[1].s("event"), events[1].i("wait_seconds"), events[1].s("resolved_by")),
        ("working", "asked", "answered", 8, "stale"));
}

#[test]
fn third_party_and_provider_pauses_do_not_ask_the_human() {
    let w = world();
    let (id, _) = at_work(&w, false, 1);
    in_pane(&w, task(&id).at("link").s("pane"));
    ok(&["report", &id, "--state", "blocked", "--motif", "message-tiers", "--kind", "other", "--msg", "I asked Alex", "--question", "May I continue?", "--suggest", "Yes, continue.", "--pourquoi", "The work is ready for a decision."]);
    assert!(journal(&id).is_empty());
    sw::store::tasks::set(&id, json!({"stage": "failed", "failure": {"stage": "agent", "detail": "You've hit your weekly limit · resets 10pm"}})).unwrap();
    assert!(journal(&id).is_empty());
}

#[test]
fn review_103_coordinator_silence_is_measured_on_a_todo_task() {
    let w = world();
    let id = w.add("A task with no agent");
    assert_eq!(row(&id).s("state"), "idle");
    sw::store::tasks::set(&id, json!({"silentCo": {"stage": "todo"}})).unwrap();
    sw::keeper::tick_once(&w.socket, false);
    sw::keeper::tick_once(&w.socket, false);
    assert_eq!(sw::shown::states::group_of(&row(&id)), "needs you");
    let asked = journal(&id);
    assert_eq!(asked.len(), 1, "{asked:?}");
    assert_eq!((asked[0].s("event"), asked[0].s("stage")), ("asked", "todo"));
    assert!(asked[0].s("question").contains("Session silencieuse"));
    ok(&["start", &id]);
    assert_eq!(journal(&id)[1].s("resolved_by"), "jean");
}

#[test]
fn review_103_the_humans_commands_close_their_wait_as_jean() {
    let w = world();
    let check = |id: &str| {
        let events = journal(id);
        assert_eq!(events.len(), 2, "{events:?}");
        assert_eq!((events[1].s("event"), events[1].s("resolved_by"), events[1].s("by")), ("answered", "jean", "jean"));
    };
    for (command, args) in [("start", vec![]), ("report", vec!["--state", "working"])] {
        let id = w.add(command);
        ok(&["report", &id, "--state", "blocked", "--motif", "acces", "--msg", "Access needed", "--question", "May I continue?", "--suggest", "Yes, continue.", "--pourquoi", "The work is ready for a decision."]);
        ok(&[vec![command, &id], args].concat());
        check(&id);
    }
    let id = to_approval(&w, "Ready to land");
    ok(&["approve", &id]);
    check(&id);
    let (id, _) = at_work(&w, false, 2);
    ok(&["report", &id, "--state", "blocked", "--motif", "acces", "--msg", "Access needed", "--question", "May I continue?", "--suggest", "Yes, continue.", "--pourquoi", "The work is ready for a decision."]);
    ok(&["tell", &id, "Access is ready."]);
    check(&id);
}

#[test]
fn review_103_closing_an_unanswered_wait_is_stale() {
    let w = world();
    let check = |id: &str| {
        let events = journal(id);
        assert_eq!(events.len(), 2, "{events:?}");
        assert_eq!((events[1].s("event"), events[1].s("resolved_by"), events[1].s("by")), ("answered", "stale", "stale"), "{id}");
    };
    let id = w.add("Control failed");
    ok(&["report", &id, "--state", "error", "--msg", "Le contrôle échoue"]);
    ok(&["archive", &id]);
    check(&id);
    let id = w.add("Stopped without a summary");
    sw::store::tasks::set(&id, json!({"stage": "nosummary"})).unwrap();
    ok(&["finish", &id]);
    check(&id);
    for state in ["done", "idle"] {
        let id = w.add("Access needed");
        ok(&["report", &id, "--state", "blocked", "--motif", "acces", "--question", "May I continue?", "--suggest", "Yes, continue.", "--pourquoi", "The work is ready for a decision."]);
        ok(&["report", &id, "--state", state]);
        check(&id);
    }
}

#[test]
fn review_103_report_with_title_refuses_an_invalid_blocked_report_before_creating_a_task() {
    let _w = world();
    for suffix in [vec![], vec!["--motif", "unknown"]] {
        let why = refused(&[vec!["report", "--title", "Essai", "--state", "blocked"], suffix].concat());
        assert!(why.contains("Choices: regle-metier, acces, message-tiers, outil-en-panne, attente-resultat"), "{why}");
        assert!(sw::store::tasks::all().is_empty());
    }
    let why = refused(&["report", "--title", "Essai", "--state", "blocked", "--motif", "attente-resultat"]);
    assert_eq!(why, "attends toi-même ; report --state working --eta <minutes> ; le board te réveille à cette heure");
    assert!(sw::store::tasks::all().is_empty());
    let why = refused(&["report", "--title", "Essai", "--state", "blocked", "--motif", "acces"]);
    assert!(why.contains("needs an id"), "{why}");
    assert!(sw::store::tasks::all().is_empty());
}
