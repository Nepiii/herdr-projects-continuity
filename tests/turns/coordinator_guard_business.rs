//! The guard on a coordinator's last message (coordinator/ask_guard.rs) and a business rule: a verb of the
//! board said of a product's behaviour ("sans relance", "relancer le client") asks nothing of the board, and a question
//! about a business rule passes; the same verb aimed at a task ("Relance DEMO-192 ?") is still held back.
use crate::common;
use common::*;
use sw::coordinator::ask_guard::asks_board_action;

/// DEMO-192: the coordinator passing on an agent's questions on the business rules of a late-departure alert, held
/// back twice for its "sans relance".
const DEMO_192: &str = "DEMO-192 attend vos réponses à 6 questions sur le premier ticket du bloc 3 : alerter quand un camion n'est pas parti à l'heure. Je n'y réponds pas à votre place, car ce sont des règles métier et un mail au client.

Ses questions, avec sa recommandation :
1. Un camion est considéré comme parti dès que son compteur a avancé de plus de 1 km après l'heure de prise de service, où qu'il soit garé. Recommandé : oui.
2. L'alerte part si le camion n'a pas bougé 30 min après l'heure de prise de service.
4. En attendant les SMS, l'alerte part par mail avec vous en copie, comme les alertes de planning. Recommandé : oui.
5. Une seule alerte par service, sans relance, et aucun message quand le camion finit par partir. Recommandé : oui.
6. Un mail au client. Il le prépare avec /message et vous le validez avant l'envoi.

Ma recommandation : oui aux 6, avec ses propositions. Répondez « oui » pour tout accepter, ou donnez le numéro de ce que vous changez.";

#[test]
fn a_question_on_a_business_rule_passes_even_with_a_verb_of_the_board_in_it() {
    let _w = world();
    let pass = [
        DEMO_192,
        // The agent's own words, as a question.
        "Pour DEMO-192 : 5. Une seule alerte par service, sans relance, et aucun message quand le camion finit par partir ? Je recommande oui.",
        "Sur DEMO-192, une alerte qui relance le client par mail après 3 jours sans réponse ?",
        "DEMO-192 : la relance d'une facture impayée part au bout de 30 jours, tu confirmes ?",
        "DEMO-192 : quand le camion termine sa tournée, on envoie un message au conducteur ?",
        "Sur DEMO-192, cet engagement de délai, on le relance auprès du client ?",
    ];
    for m in pass { assert_eq!(asks_board_action(m), None, "should pass: {m}"); }
}

#[test]
fn the_same_verb_aimed_at_a_task_or_its_review_is_still_held_back() {
    let _w = world();
    for m in ["Relance DEMO-192 ?", "Tu relances la revue d'DEMO-192 ?", "DEMO-192 est bloquée. Tu la relances ?", "Une seule chose : relance la revue d'DEMO-192.",
        // A business word near the verb, the task named a sentence before or by a pronoun (review round 1).
        "DEMO-192 : la revue est passée. Tu fusionnes pour livrer le client ?", "DEMO-192 a échoué. Tu relances avec un message plus clair ?",
        "DEMO-192 est prête. Tu l'approuves pour que le client l'ait vite ?", "DEMO-192 est prête. Approuve pour que le client l'ait ?",
        "DEMO-192 est bloquée. Relance pour le client ?", "DEMO-192 : la revue a échoué. Je relance le fix pour le client ?",
        // A business word as the verb's object, asked of the human, the task named a sentence before (review round 2).
        "DEMO-192 est prête. Approuve les messages ?", "DEMO-192 is stuck. Retry the invoice change?", "DEMO-192 is ready. Approve the user flow?",
        "DEMO-192 a échoué. Tu relances le dossier ?", "DEMO-192 a échoué. Relance la commande ?", "DEMO-192 est prête. Tu termines les rappels ?",
        "DEMO-192 : la revue est passée. Tu approuves la livraison au client ?",
        // The same, asked as "we" or "it must be done", or as a noun with an order.
        "DEMO-192 a échoué. On relance la commande ?", "DEMO-192 est prête. Il faut approuver les messages ?", "DEMO-192 a échoué. Fais la relance des messages."] {
        assert!(asks_board_action(m).is_some(), "should be held back: {m}");
    }
}
