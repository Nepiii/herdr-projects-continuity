//! The guard on a coordinator's messages lets through what only Jean can give (coordinator/jeans_own.rs): DEMO-118 of
//! 13/12/2026, a risky task whose risk review found the risks not handled, refused to the coordinator's yes even with
//! --anyway, whose message to Jean was held back three times; and the answer to Jean's own "donne-moi la commande".
use crate::common;
use common::*;
use serde_json::{json, Value};
use sw::coordinator::ask_guard::{decision, held_back};
use sw::json::*;
use sw::store::tasks::{update, Change};

/// A task at its yes: `risky` with a risk review at high that found the risks not handled (DEMO-118), or ordinary.
fn at_approval(w: &World, risky: bool) -> String {
    let id = w.add("Migration des comptes");
    update(&id, |t| {
        t.put("stage", "approval"); t.put("state", "blocked"); t.put("reviewedHead", "abc1234def");
        t.put("risk", json!({ "class": if risky { "risqué" } else { "ordinaire" } }));
        if risky { t.put("riskReview", json!({ "head": "abc1234def", "effort": "high", "meets": false, "text": "La migration supprime une colonne sans sauvegarde.", "findings": [{ "severity": "critical", "subject": "Colonne supprimée sans sauvegarde en production.", "category": "production", "proof": { "ran": "lu la migration", "saw": "DROP COLUMN" } }] })); }
        Ok(Change::Write)
    }).unwrap();
    id
}
/// The coordinator's message to Jean after the board refused its yes: how to approve, with the key and the command.
fn asks_jean(short: &str) -> String { format!("Le board a refusé mon approbation de {short} : sa revue du risque (effort high) a trouvé les risques non maîtrisés. Seul ton accord passe. Approuve-la : Ctrl+L sur {short} dans le board, ou tape `herdr-projects approve {short}` dans ton propre terminal.") }
fn conversation(w: &World, prompt: &str, said: &str) -> String {
    let file = w.base.join("coordinator-jean.jsonl");
    let line = |role: &str, content: Value| json!({ "type": role, "timestamp": "2026-12-13T10:00:00.000Z", "message": { "id": "m1", "role": role, "content": content, "stop_reason": "end_turn" } }).to_string();
    std::fs::write(&file, [line("user", json!(prompt)), line("assistant", json!([{ "type": "text", "text": said }]))].join("\n") + "\n").unwrap();
    file.display().to_string()
}

#[test]
fn demo_118_a_message_that_asks_jean_for_a_yes_the_board_refused_the_coordinator_passes() {
    let w = world();
    let id = at_approval(&w, true);
    let m = asks_jean(&short(&id));
    assert!(sw::coordinator::ask_guard::asks_board_action(&m).is_some(), "its words do ask for an action of the board");
    assert_eq!(held_back(&m), None, "the task's state says only Jean can give it");
    assert_eq!(decision(&json!({ "last_assistant_message": m }), true), None);
    assert!(!sw::coordinator::held::hidden(&m, true), "the board shows it too");
    // The board's refusal says how Jean gives it: the key of the board, the command, and in which terminal.
    let why = sw::finish::risk_review::jeans(&sw::store::tasks::find(&id).unwrap()).expect("refused");
    let yes = sw::board::keys::key_name("yes");
    for words in ["ask Jean", yes.as_str(), &format!("herdr-projects approve {id}"), "no agent's session", "Claude Code"] { assert!(why.contains(words), "{words}: {why}"); }
}
#[test]
fn a_message_that_asks_jean_for_what_the_coordinator_can_do_itself_is_still_held_back() {
    let w = world();
    let id = at_approval(&w, false);
    let m = asks_jean(&short(&id));
    assert!(held_back(&m).is_some(), "an ordinary task: the coordinator approves it itself");
    assert!(decision(&json!({ "last_assistant_message": m }), true).is_some());
    // Jean asked nothing of the kind in that turn: held back too.
    let file = conversation(&w, &format!("Où en est {} ?", short(&id)), &m);
    assert!(decision(&json!({ "transcript_path": file }), true).is_some());
    // Nor does the board's own news count as Jean's request.
    let file = conversation(&w, "Board: donne la commande pour la tâche", &m);
    assert!(decision(&json!({ "transcript_path": file }), true).is_some());
}
#[test]
fn the_answer_to_jeans_own_request_for_the_command_passes() {
    let w = world();
    let id = at_approval(&w, false);
    let m = format!("Voici la commande : `herdr-projects approve {}`. Tape-la dans ton terminal.", short(&id));
    assert!(held_back(&m).is_some());
    for prompt in ["Donne moi la commande pour approve", "Comment je fais pour l'approuver ?", "I cannot approve either wtf. Ive no way to approve ??", "Which command do I type to approve it?"] {
        let file = conversation(&w, prompt, &m);
        assert_eq!(decision(&json!({ "transcript_path": file.clone(), "last_assistant_message": m }), true), None, "{prompt}");
        assert!(sw::coordinator::jeans_own::answers(std::path::Path::new(&file), &m), "the board shows it too: {prompt}");
    }
    // Held back once in that turn: the hook's word back is no request of Jean's, and the answer still passes.
    let file = w.base.join("coordinator-jean.jsonl");
    let mut rows = std::fs::read_to_string(&file).unwrap();
    rows.push_str(&json!({ "type": "user", "message": { "role": "user", "content": format!("Stop hook feedback:\n{}", sw::coordinator::ask_guard::HELD) } }).to_string());
    rows.push('\n');
    std::fs::write(&file, rows).unwrap();
    assert_eq!(decision(&json!({ "transcript_path": file.display().to_string(), "last_assistant_message": m }), true), None);
}
#[test]
fn an_ask_for_an_ordinary_task_in_the_same_message_as_a_jean_only_one_is_still_held_back() {
    let w = world();
    let (risky, plain) = (short(&at_approval(&w, true)), short(&at_approval(&w, false)));
    let m = format!("{risky} attend ton accord, le board me le refuse. Et approuve aussi {plain} : Ctrl+L sur {plain} dans le board.");
    let held = held_back(&m).expect("the ask about the ordinary task is held back");
    assert!(held.contains(&plain.to_lowercase()), "{held}");
    assert!(decision(&json!({ "last_assistant_message": m }), true).is_some());
    // A sentence that names no task reads the message's: held back unless every task it names is Jean's only.
    let m = format!("{risky} et {plain} attendent. Approuve-les avec Ctrl+L.");
    assert!(held_back(&m).is_some(), "{m}");
    let m = format!("{risky} attend, le board me refuse le oui. Approuve-la avec Ctrl+L.");
    assert_eq!(held_back(&m), None, "{m}");
}
#[test]
fn a_request_of_jean_about_something_else_lets_no_ask_through() {
    use sw::coordinator::jeans_own::asks_how;
    for p in ["how do I read the logs?", "Comment je fais pour voir le rapport ?", "Donne-moi le moyen de lire ça", "C'est quoi la commande pour lister ?"] { assert!(asks_how(p).is_none(), "{p}"); }
    let w = world();
    let id = at_approval(&w, false);
    let m = format!("Approuve {} : Ctrl+L dans le board.", short(&id));
    for p in ["how do I read the logs?", "Comment je fais pour voir le rapport ?"] {
        assert!(decision(&json!({ "transcript_path": conversation(&w, p, &m), "last_assistant_message": m }), true).is_some(), "{p}");
    }
    // Jean asked how to send a task back: an ask to approve is not that answer.
    assert!(decision(&json!({ "transcript_path": conversation(&w, "Comment je renvoie la revue ?", &m), "last_assistant_message": m }), true).is_some());
    // Jean asked about another task: an ask about this one is not that answer.
    let other = short(&at_approval(&w, false));
    assert!(decision(&json!({ "transcript_path": conversation(&w, &format!("Donne-moi la commande pour approuver {other}"), &m), "last_assistant_message": m }), true).is_some());
}
#[test]
fn review_round_2_a_question_about_something_else_and_a_send_back_of_a_jean_only_task_are_held_back() {
    let w = world();
    let (risky, plain) = (short(&at_approval(&w, true)), short(&at_approval(&w, false)));
    for (prompt, m) in [
        ("how do I see what got merged today?", format!("Approuve {plain} : Ctrl+L")),
        ("how do I read the review?", format!("Renvoie {plain} en revue : herdr-projects review {plain}")),
        ("Comment je relance le serveur ?", format!("Appuie sur Ctrl+L sur {plain} dans le board.")),
    ] { assert!(decision(&json!({ "transcript_path": conversation(&w, prompt, &m), "last_assistant_message": m }), true).is_some(), "{prompt} → {m}"); }
    // Sending the work back is the coordinator's, on a task only Jean can approve too.
    assert!(held_back(&format!("Renvoie {risky} en revue : `herdr-projects review {risky}` dans ton terminal.")).is_some());
}
#[test]
fn review_round_3_a_question_whose_object_is_a_pronoun_in_another_place_lets_nothing_through() {
    let w = world();
    let plain = short(&at_approval(&w, false));
    let m = format!("Approuve {plain} : Ctrl+L dans le board.");
    for prompt in ["Comment je valide ça sur Jira ?", "How do I merge this branch on GitHub?", "how do I approve it in Slack?", "Comment je fais pour fusionner ça dans git en local ?", "how do I approve the deploy?"] {
        assert_eq!(sw::coordinator::jeans_own::asks_how(prompt), None, "{prompt}");
        assert!(decision(&json!({ "transcript_path": conversation(&w, prompt, &m), "last_assistant_message": m }), true).is_some(), "{prompt}");
    }
    for prompt in ["how do I approve it on the board?", "Comment je valide ça dans le board ?", "Comment je fais pour l'approuver ?"] { assert_eq!(sw::coordinator::jeans_own::asks_how(prompt), Some("approve"), "{prompt}"); }
}
