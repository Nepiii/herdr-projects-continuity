//! A question its agent ended a turn on in words, with no report, or reported later in other words, is not a pull
//! request's description once another turn began (finish/work_note.rs).
use super::body::{pr_world, work, NOTE};
use super::note_turns::{approval, asks, begun, own_turn, report, reports, rests, said, why};
use crate::common;
use common::*;
use serde_json::json;
use sw::actions::{filing, finish_line, talk};
use sw::json::*;

/// A turn that ends on its last words, in its own conversation, with this note and no report.
fn ends_on(w: &World, id: &str, words: &str, note: &str) {
    leaves_note(id, note);
    let pane = task(id).at("link").t("pane");
    let file = w.root.parent().unwrap_or(&w.root).join(format!("said-{}.jsonl", task(id).i("n")));
    let now = sw::clock::now() + 1000;
    let lines = [json!({ "type": "user", "uuid": "u1", "timestamp": sw::clock::iso(now), "message": { "role": "user", "content": "Vas-y" } }),
        json!({ "type": "assistant", "uuid": "a1", "timestamp": sw::clock::iso(now + 1), "message": { "id": "msg_words", "role": "assistant", "content": [{ "type": "text", "text": words }], "stop_reason": "end_turn" } })];
    std::fs::write(&file, lines.iter().map(|l| format!("{l}\n")).collect::<String>()).unwrap();
    sw::store::tasks::set(id, json!({ "transcript": file.display().to_string() })).unwrap();
    w.patch(|s| { let seq = s.i("seq") + 1; for p in s["panes"].as_array_mut().unwrap() { if p.s("pane_id") == pane { p["agent"]["completion"] = json!(seq); } } });
    set_status(w, &pane, "done");
    settle(id);
    assert_eq!((task(id).s("stage"), task(id).s("said")), ("working", words));
}

#[test]
fn a_question_asked_in_words_with_no_report_is_not_the_description_once_it_is_answered() {
    for (words, note) in [("Bleu ou vert ?", "Bleu ou vert ?"), ("J'hésite.\n**Bleu ou vert ?**", "J'attends le choix de la couleur.")] {
        let w = pr_world(json!([{ "status": "working" }, reports(2, "Vert.")]));
        let id = begun(&w, "En mots");
        ends_on(&w, &id, words, note);
        assert_eq!((row(&id).s("state"), row(&id).s("kind")), ("blocked", "question"));
        sw::clock::advance(5000);
        talk::tell(&id, "Vert.", false).unwrap();
        approval(&id);
        assert_eq!(said(&w), "Vert.");
        assert!(why(&id).contains("a question"), "{}", why(&id));
    }
}

#[test]
fn a_question_in_words_answered_in_the_agent_s_terminal_is_not_the_description() {
    let w = pr_world(json!([work(1, json!({ "status": "working", "note": null }))]));
    let id = begun(&w, "Au clavier");
    ends_on(&w, &id, "Bleu ou vert ?", "Bleu ou vert ?");
    own_turn(&w, &id, || report(&id, "ready", filing::Report { msg: "Vert.".into(), ..Default::default() }));
    approval(&id);
    assert_eq!(said(&w), "Vert.");
}

#[test]
fn a_question_in_words_whose_stop_was_not_seen_is_not_the_description() {
    let w = pr_world(json!([{ "status": "working" }, reports(2, "Vert.")]));
    let id = begun(&w, "En mots, vite");
    leaves_note(&id, "Bleu ou vert ?");
    w.patch(|s| for p in s["panes"].as_array_mut().unwrap() { if p.at("agent").is_object() { p["agent"]["status"] = json!("done"); } });
    sw::clock::advance(5000);
    talk::tell(&id, "Vert.", false).unwrap();
    approval(&id);
    assert_eq!(said(&w), "Vert.");
}

#[test]
fn finished_by_hand_on_its_last_question_the_note_of_that_turn_is_still_the_description() {
    let w = pr_world(json!([work(1, json!({ "status": "working", "note": null }))]));
    let id = begun(&w, "Fini à la main");
    ends_on(&w, &id, "Je peux finir ?", NOTE);
    finish_line::finish_anyway(&id).unwrap();
    approval(&id);
    assert_eq!(said(&w), NOTE);
}

#[test]
fn a_question_reported_in_other_words_a_turn_later_is_not_the_description() {
    let w = pr_world(json!([rests("Bloqué : le total doit-il inclure la TVA ou non ? J'attends la réponse."), reports(2, "Fait.")]));
    let id = begun(&w, "Autres mots");
    own_turn(&w, &id, || asks(&id, "TVA incluse dans le total ?"));
    talk::tell(&id, "Oui.", false).unwrap();
    approval(&id);
    assert_eq!(said(&w), "Fait.");
}

#[test]
fn an_answered_question_stays_out_when_the_next_turn_ends_on_another_one_and_you_finish_by_hand() {
    let w = pr_world(json!([{ "status": "working" }, work(1, json!({ "status": "working", "note": null }))]));
    let id = begun(&w, "Deux questions");
    ends_on(&w, &id, "Bleu ou vert ?", "Bleu ou vert ?");
    sw::clock::advance(5000);
    talk::tell(&id, "Vert.", false).unwrap();
    settle(&id);
    own_turn(&w, &id, || {});
    finish_line::finish_anyway(&id).unwrap();
    approval(&id);
    assert!(!task(&id).at("prText").b("note") && why(&id).contains("a question"), "{} {}", task(&id).at("prText"), why(&id));
}
