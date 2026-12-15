//! The guard on a coordinator's last message (coordinator/ask_guard.rs) lets through a report that asks the human for
//! nothing, even when its descriptive sentences say "approuver", "toi" or "ton accord": three real messages of a
//! project's coordinator held back on 15/12/2026, replayed word for word (only the names of the tasks are changed).
use crate::common;
use common::*;
use serde_json::json;
use sw::coordinator::ask_guard::{asks_all, decision};

/// DEMO-23 merged: what the fix changes, and what the coordinator did.
const MERGED: &str = "DEMO-23 est fusionnée, et la VM a maintenant la version 1.2.64 du board, qui inclut DEMO-22 à 25.

- **DEMO-23 :** la garde des coordinateurs laisse passer la façon d'approuver qui n'appartient qu'à toi, et la réponse à une question que tu viens de poser.
- **DEMO-212 :** j'ai reposé sa branche. Cette fois, le board l'a prise en compte : la tâche suit `stockage-proposition-212`. J'ai réveillé son agent pour qu'il reprenne la vérification, la revue et la fusion.

Updated DEMO-212 (settings: workspace.branch) and told its agent.";
/// DEMO-172 no longer waits: what the coordinator launched, and why.
const CHECKED: &str = "DEMO-172 n'attend plus d'approbation : elle passe son check en ce moment, donc elle a été approuvée ou relancée entre-temps. J'ai lancé DEMO-23 pour que la garde du board ne retienne plus la façon d'approuver qui n'appartient qu'à toi.

Added DEMO-23 and started an agent on it.";
/// Nothing critical: why the board reserved it to Jean, and what DEMO-24 changes.
const LAUNCHED: &str = "Tu as raison, il n'y avait rien de critique. Le seul point concernait l'ordre de mise en service : la migration d'DEMO-172 change une vérification qu'une intervention déjà prévue (`int-2232-02`) devra relire. La relecture du risque juge elle-même la migration sûre. Le board l'a pourtant réservée à toi, parce qu'il bloque toute relecture du risque négative, alors que ta règle ne te fait remonter que la production, l'argent, les clients, les règles métier et les secrets.

J'ai lancé DEMO-24, avec deux changements :
- **Quand l'approbation te revient :** seulement quand le risque relève de ta liste. Sinon, la tâche repart seule chez son agent, puis le coordinateur décide.
- **Comment tu es prévenu :** quand c'est vraiment à toi, par une notification hors du board, avec la façon d'approuver.

DEMO-172 est débloquée et passe son check.

Added DEMO-24 and started an agent on it.";

#[test]
fn reports_that_say_what_was_done_or_what_a_fix_changes_pass() {
    let _w = world();
    let held: Vec<Vec<String>> = [MERGED, CHECKED, LAUNCHED].iter().map(|m| asks_all(m)).collect();
    assert_eq!(held, vec![Vec::<String>::new(); 3], "every one should pass");
    for m in [MERGED, CHECKED, LAUNCHED] { assert_eq!(decision(&json!({ "last_assistant_message": m }), true), None, "the hook lets it through: {m}"); }
}

#[test]
fn a_rule_or_a_fix_said_in_the_third_person_or_the_past_asks_nothing() {
    let _w = world();
    // The one form described.rs lets through: the action named only as "la façon d'approuver", whose it is beside it.
    for m in [
        "DEMO-23 : la garde laisse passer la façon d'approuver qui n'appartient qu'à toi.",
        "J'ai lancé DEMO-23 pour que la garde ne retienne plus la façon d'approuver qui n'appartient qu'à toi.",
        "Avec DEMO-24, quand c'est vraiment à toi, une notification hors du board donne la façon d'approuver.",
        "Le board réserve à Jean la façon d'approuver DEMO-24.",
        "Le board l'a réservée à toi, parce qu'il bloque toute relecture du risque négative.",
    ] { assert_eq!(asks_all(m), Vec::<String>::new(), "should pass: {m}"); }
}

#[test]
fn the_way_to_act_named_beside_a_real_request_is_still_held_back() {
    let _w = world();
    for m in [
        "C'est à toi d'approuver DEMO-23.",
        "Voici la façon d'approuver DEMO-23 : approuve-la depuis le board.",
        "La garde laisse passer la façon d'approuver ; relance DEMO-24 maintenant.",
        "Tu as le droit de relancer DEMO-24 : peux-tu la relancer ?",
        "Il reste ton geste de relancer DEMO-24.",
        // The review of the task: the way to act named without a possessive, beside a real request.
        "Tu as le droit de relancer DEMO-24, fais-le.",
        "Fais le geste d'approuver DEMO-24.",
        "Il faut que tu trouves le moyen de relancer DEMO-24.",
        "Peux-tu prendre le moyen de relancer DEMO-24 ?",
        // A real request in a clause of cause, or once it is Jean's turn, still asks.
        "DEMO-24 attend ton accord pour approuver.",
        "Quand c'est à toi, relance DEMO-24.",
        "Le board la réserve à toi, parce que tu dois relancer DEMO-24.",
        "La carte de DEMO-24 attend ton accord pour approuver.",
        // Review 3: what still asks inside a frame that describes.
        "Il reste DEMO-24, dont tu dois approuver la revue.",
        "Voici DEMO-24 où tu dois approuver la revue.",
        "Il ne reste qu'à toi d'approuver DEMO-24.",
        "Si c'est à toi, tu relances DEMO-24.",
        "Quand c'est à toi, tu approuves DEMO-24.",
        "Approuve DEMO-24, qui n'appartient qu'à toi.",
        // Review 4: ordinary requests in the present, and "attend ton accord" in a clause of cause.
        "Tu approuves maintenant DEMO-24.",
        "Tu relances vite DEMO-24.",
        "DEMO-24 est prête : tu approuves.",
        "Tu approuves toi-même DEMO-24.",
        "Tu fusionnes aujourd'hui DEMO-24.",
        "Tu approuves directement DEMO-24 depuis le board.",
        "Quand c'est à toi, tu approuves maintenant DEMO-24.",
        "DEMO-24 : tu approuves, puis je fusionne.",
        "Tu relances une dernière fois DEMO-24.",
        "DEMO-24 est en pause car elle attend ton accord pour approuver.",
        "Je bloque sur DEMO-24 parce qu'elle attend ton accord pour la relancer.",
        // Jean, last round: "tu <verbe du board>" said to him in the present asks, whatever follows it.
        "DEMO-24 est prête : tu approuves depuis le board.",
        "Pour DEMO-24, tu approuves depuis ton téléphone.",
        "DEMO-24 attend : tu fusionnes en un geste.",
        "DEMO-24 attend sa revue, tu approuves par le board.",
        "DEMO-24 est prête : tu relances avec la touche du board.",
        "DEMO-24 attend ton accord pour relancer chaque étape.",
        "Avec DEMO-24, tu approuves depuis la notification hors du board.",
        "DEMO-24 change comment tu es prévenu, avec la façon dont tu approuves.",
        "Avec DEMO-24, quand c'est vraiment à toi, tu approuves la revue depuis la notification.",
    ] { assert!(!asks_all(m).is_empty(), "should be held back: {m}"); }
}
