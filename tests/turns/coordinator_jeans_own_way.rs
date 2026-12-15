//! The guard on a coordinator's messages lets through the way Jean approves a task only Jean can approve: DEMO-172 of
//! 15/12/2026, a risky task whose risk review found the risks not handled, whose coordinator had four messages in a row
//! held back by the board (the way the refusal names, word for word; the answer to Jean's "donne la commande pour
//! approuver"; the answer to Jean's attempt that failed in root's terminal), so that Jean never learnt how to approve it.
use crate::common;
use common::*;
use serde_json::{json, Value};
use sw::coordinator::ask_guard::{decision, held_back};
use sw::json::*;
use sw::store::tasks::{update, Change};

/// A task at its yes, risky with its risk review against it (DEMO-172), or ordinary.
fn at_approval(w: &World, risky: bool) -> String {
    let id = w.add("Migration : base et siège des régularisations");
    update(&id, |t| {
        t.put("stage", "approval"); t.put("state", "blocked"); t.put("reviewedHead", "3a2725fabc");
        t.put("risk", json!({ "class": if risky { "risqué" } else { "ordinaire" } }));
        if risky { t.put("riskReview", json!({ "head": "3a2725fabc", "effort": "high", "meets": false, "text": "La migration elle-même est sûre ; elle demande d'appliquer d'abord le script de la veille.", "findings": [{ "severity": "major", "subject": "Le script de la veille doit être appliqué en production avant la migration.", "category": "production", "proof": { "ran": "lu la migration", "saw": "ordre requis" } }] })); }
        Ok(Change::Write)
    }).unwrap();
    short(&id)
}
/// The coordinator's messages of 15/12/2026, word for word, about task `id` (DEMO-172) and its build `build` (DEMO-169).
fn said(id: &str, build: &str) -> [String; 6] {
    [
        format!("Il te reste à approuver {id} (la migration des régularisations) sur le board : sélectionne-le et fais ctrl+l (Approve). Le board refuse que je l'approuve parce que sa revue du risque conclut à des « risks not handled ». Le point majeur de cette revue est pourtant réglé : il demandait d'appliquer d'abord le script de la veille, et la session du bloc 2 a appliqué et vérifié xyz-2232-03 aujourd'hui à 11:14 UTC.\n\nIl reste un point mineur. Les colonnes base et siège peuvent rester vides si un ancien code écrit une régule avant la migration, mais l'ordre suivi évite ce cas. Après ton approbation, la session du bloc 2 lance la migration avec la commande `migration`, puis termine le build {build}."),
        format!("Le board a refusé que j'approuve {id} (« its risk review (effort high) found the risks not handled ») et dit de te demander : approuve-le sur le board (ctrl+l, Approve), car son point majeur est réglé depuis l'application de xyz-2232-03 aujourd'hui à 11:14 UTC."),
        format!("{id} n'est pas approuvé : le board a refusé `approve {id}` (« its risk review (effort high) found the risks not handled ») et réserve cette approbation à Jean, « on the board, ctrl+l (Approve) on {id} »."),
        format!("Tape cette commande dans un terminal à toi, qui ne soit pas une session d'agent (Claude Code ou Codex) :\n\n```\nherdr-projects approve {id}\n```\n\nTu peux aussi sélectionner {id} sur le board et faire ctrl+l (Approve)."),
        format!("Comme le dit le refus du board : « Jean gives it on the board, ctrl+l (Approve) on {id}, or by typing herdr-projects approve {id} in a terminal of Jean's own: one that is no agent's session »."),
        format!("La commande n'est pas dans le PATH de root, et le board tourne sous l'utilisateur `agent`. Le plus simple : sélectionne {id} sur le board et fais ctrl+l (Approve).\n\nSi tu préfères le terminal, lance-la sous l'utilisateur `agent`, avec son chemin complet :\n\n```\nsudo -u agent -i /home/me/.herdr-projects/data/bin/herdr-projects approve {id}\n```"),
    ]
}
/// A conversation as Claude Code keeps it: each row (role, content) in turn.
fn conversation(w: &World, rows: &[(&str, Value)]) -> String {
    let file = w.base.join("coordinator-demo-172.jsonl");
    let line = |(role, content): &(&str, Value)| json!({ "type": role, "timestamp": "2026-12-15T11:21:38.174Z", "message": { "role": role, "content": content } }).to_string();
    std::fs::write(&file, rows.iter().map(line).collect::<Vec<_>>().join("\n") + "\n").unwrap();
    file.display().to_string()
}
fn text(s: &str) -> Value { json!([{ "type": "text", "text": s }]) }
/// What the board types into the coordinator's chat when it holds a message back (held.rs).
fn board_held() -> Value { json!(sw::coordinator::held::order_text("")) }

#[test]
fn demo_172_every_message_that_gives_jean_the_way_to_approve_passes() {
    let w = world();
    let (id, build) = (at_approval(&w, true), at_approval(&w, false));
    for m in said(&id, &build) {
        assert_eq!(held_back(&m), None, "{m}");
        assert_eq!(decision(&json!({ "last_assistant_message": m }), true), None, "{m}");
        assert!(!sw::coordinator::held::hidden(&m, true), "the board shows it: {m}");
    }
    // A command quoted for Jean to type is still read; the board's words quoted are not.
    assert_eq!(held_back(&format!("Tape « herdr-projects approve {id} » dans ton terminal.")), None);
    let back = sw::board::keys::chord(sw::board::keys::K::SendBack);
    assert!(held_back(&format!("Le board dit « its risk review found the risks not handled » : renvoie {id} en revue avec {back}.")).is_some(), "sending the work back stays the coordinator's");
}
#[test]
fn demo_172_the_answer_to_jeans_request_passes_after_the_board_held_a_message_back() {
    let w = world();
    let (id, build) = (at_approval(&w, false), at_approval(&w, false));
    let m = said(&id, &build);
    // Jean asks for the command, the board holds the answer back, the coordinator answers again.
    assert!(held_back(&m[3]).is_some(), "an ordinary task: only Jean's request lets it through");
    let file = conversation(&w, &[("user", json!("donne la commande pour approuver")), ("assistant", text(&m[3])), ("user", board_held()), ("assistant", text(&m[3]))]);
    assert!(sw::coordinator::jeans_own::answers(std::path::Path::new(&file), &m[3]), "the board's own word back is no new turn");
    assert_eq!(decision(&json!({ "transcript_path": file.clone(), "last_assistant_message": m[3] }), true), None);
    assert_eq!(decision(&json!({ "transcript_path": file, "last_assistant_message": m[4] }), true), None);
    // Jean pastes the attempt that failed: the answer is to that.
    let failed = format!("root@vm:~# herdr-projects approve {id}\nherdr-projects: command not found\nroot@vm:~#");
    let file = conversation(&w, &[("user", json!(failed)), ("assistant", text(&m[5]))]);
    assert!(held_back(&m[5]).is_some(), "an ordinary task: only Jean's attempt lets it through");
    assert!(sw::coordinator::jeans_own::answers(std::path::Path::new(&file), &m[5]));
    assert_eq!(decision(&json!({ "transcript_path": file, "last_assistant_message": m[5] }), true), None);
    // An attempt that worked, or a command of something else, asks nothing.
    use sw::coordinator::jeans_own::tried;
    assert_eq!(tried(&format!("herdr-projects approve {id}\n{id} merged.")), None);
    assert_eq!(tried("ls: command not found"), None);
    for p in [format!("sudo -u agent -i /home/me/bin/herdr-projects approve {id}\nsudo: unknown user agent"), format!("j'ai tapé herdr-projects approve {id} et ça marche pas")] { assert_eq!(tried(&p), Some("approve"), "{p}"); }
}
#[test]
fn demo_172_an_ask_for_what_the_coordinator_can_do_itself_is_still_held_back() {
    let w = world();
    let (id, build) = (at_approval(&w, false), at_approval(&w, false));
    let m = said(&id, &build);
    // What follows Jean's own step is someone else's only when it asks nothing of Jean (review round 1).
    for m in [format!("Après ton accord, {id} est à approuver sur le board, approuve-le."), format!("Après ton accord, {id} attend : approuve-le."), format!("Après ton accord, la session approuve {id}, et toi approuve {build}."),
        // Review round 2: an order after a comma, with no pronoun on it.
        format!("Après ton accord, {id} est prête, approuve maintenant."), format!("Après ton accord, {id} est prête, puis approuve."),
        format!("Après ton accord, {id} sera fusionnée, approuve sur le board."), format!("Après ton accord, l'agent part, relance aussi la revue de {id}.")] {
        assert!(held_back(&m).is_some(), "{m}");
    }
    for m in &m[..2] {
        assert!(held_back(m).is_some(), "an ordinary task: the coordinator approves it itself: {m}");
        let file = conversation(&w, &[("user", json!(format!("Où en est {id} ?"))), ("assistant", text(m))]);
        assert!(decision(&json!({ "transcript_path": file, "last_assistant_message": m }), true).is_some(), "{m}");
    }
}
#[test]
fn demo_172_the_refusal_gives_a_command_root_can_run() {
    let w = world();
    let id = at_approval(&w, true);
    let why = sw::finish::risk_review::jeans(&sw::store::tasks::find(&id).unwrap()).expect("refused");
    let full = sw::flow::send::launcher_file().display().to_string();
    assert!(why.contains(&format!("sudo -u ")) && why.contains(&format!("-i {full} approve ")), "{why}");
    assert!(sw::coordinator::ask_guard::words(None).contains("sudo -u "), "the guard's own words name it too");
}
