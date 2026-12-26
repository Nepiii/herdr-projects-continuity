//! The guard on a coordinator's last message (coordinator/aim.rs, object.rs): a verb that may be said of anything
//! ("réessaie", "relance", "renvoie", "termine", "fusionne") asks for an action of the board only when its sentence, or
//! the one right before, gives it something of the board to act on; a page, a form, a file is none. After "il a … et", the
//! verb is still said of the same one. A key or a command written out is held back whatever stands beside it.
use crate::common;
use common::*;
use sw::coordinator::ask_guard::asks_all;

/// A signature asked for on the human's own machine and a look at a test page, whose form may refuse (26/12/2026, rewritten).
const PAGE: &str = "**Le plan des salles est prêt à regarder : http://192.0.2.10:3000** (ton Mac doit être sur le réseau).

Il rejoue les réservations de mardi. Clique une salle pour voir sa journée. Dis ce que tu gardes et ce que tu changes dans la fenêtre de DEMO-12, l'agent du plan.

- **Météo** : il manque la clé du service. Colle-la sur http://192.0.2.10:3000/cle, jamais dans un chat. L'agent corrige en ce moment un problème sur cette page : si l'envoi est refusé, réessaie un peu plus tard.
- **Salles sans étage** : 7 des 35 salles n'ont pas d'étage. Il faudra les compléter pour la vraie page.

**Le rappel du soir est fusionné (DEMO-13)**, mais pas encore en service. La répétition sur une copie est passée, avec retour arrière vérifié.

La fenêtre de signature est ouverte sur ton Mac.

Tu réponds « oui » sur le Mac pour mettre en service le rappel du soir ?";
/// An agent that started again, in a message that asks nothing (26/12/2026, rewritten).
const AGENT: &str = "DEMO-12 (proposition pour le rappel du soir) est repartie. Son agent attendait une réponse à la fenêtre de reprise de session. J'ai choisi l'option recommandée, il a résolu le conflit et relance les contrôles.

**La suite de la nuit :**
- **Bloc 2 :** il répète la mise en service de la correction des étages (DEMO-13) à 4h20. Il te demandera ta signature dans la journée.
- **DEMO-14 et DEMO-12 :** je peux les fusionner dès que la CI de `main` est verte. Elles ne touchent à aucun fichier de la correction des étages.

Pendant la mise en service du bloc 2, je ne lancerai ni migration ni intervention.

Tu n'as rien à faire.";

fn pass(all: &[&str]) {
    let wrong: Vec<_> = all.iter().filter(|m| !asks_all(m).is_empty()).collect();
    assert!(wrong.is_empty(), "should pass: {wrong:#?}");
}
fn held(all: &[&str]) {
    let wrong: Vec<_> = all.iter().filter(|m| asks_all(m).is_empty()).collect();
    assert!(wrong.is_empty(), "should be held back: {wrong:#?}");
}

#[test]
fn the_message_on_a_page_whose_form_may_refuse_passes() { let _w = world(); pass(&[PAGE]); }

#[test]
fn the_message_on_an_agent_that_starts_its_checks_again_passes() { let _w = world(); pass(&[AGENT]); }

#[test]
fn a_verb_on_a_page_a_form_or_a_file_passes_in_a_message_that_names_a_task() {
    let _w = world();
    pass(&[
        // What fails is what is tried again, even with the task right before.
        "DEMO-12 est en ligne. Si l'envoi est refusé, réessaie un peu plus tard.",
        "DEMO-12 : si la saisie est refusée, réessaie dans dix minutes.",
        "DEMO-12 est en ligne. Réessaie dans dix minutes si la page ne s'affiche pas.",
        "DEMO-12 is live. If the upload is refused, retry a bit later.",
        "DEMO-12 est en ligne. Si le script plante, relance dans dix minutes.",
        // The thing named as the object, or by a pronoun.
        "DEMO-12 est en ligne. Renvoie le formulaire une fois rempli.",
        "DEMO-12 est en ligne. Tu peux renvoyer le fichier demain.",
        "DEMO-12 est en ligne. Peux-tu fusionner les deux fichiers dans ton tableur ?",
        "DEMO-12 est en ligne. Le formulaire est resté vide : renvoie-le ce soir.",
        "DEMO-12 est en ligne. L'agent a corrigé la page, tu peux la relancer depuis ton navigateur.",
        // Nothing of the board in the sentence nor in the one before.
        "DEMO-12 avance. La page de test plante encore. Réessaie.",
        "DEMO-12 avance. Le formulaire était vide. Renvoie-le.",
        "DEMO-12 avance. Ouvre la page de test. Remplis tous les champs du questionnaire, puis termine.",
    ]);
}

#[test]
fn after_he_did_this_and_the_verb_is_still_said_of_him() {
    let _w = world();
    pass(&[
        "DEMO-12 est repartie. Il a résolu le conflit et relance les contrôles.",
        "DEMO-12 est repartie. L'agent a résolu le conflit et relance la revue.",
        "DEMO-12 et DEMO-13 sont reparties. Ils ont corrigé leurs tests et relance la revue.",
        "DEMO-12 : elle a corrigé le test et termine sa fiche.",
    ]);
    held(&[
        "DEMO-12 est prête. Il a résolu le conflit. Relance la revue.",
        "DEMO-12 : il a résolu le conflit, relance la revue.",
        "DEMO-12 a échoué et la revue attend : relance-la.",
        "La revue de DEMO-12 a échoué et relance-la vite.",
        "DEMO-12 : il a résolu le conflit et tu relances la revue.",
        "DEMO-12 : il a résolu le conflit et attend que tu relances la revue.",
    ]);
}

#[test]
fn a_real_request_is_still_held_back_with_a_page_or_a_file_beside_it() {
    let _w = world();
    held(&[
        "DEMO-12 a échoué, relance la revue.",
        "DEMO-12 est prête. Approuve-la.",
        "Veux-tu que j'approuve DEMO-13 ?",
        "DEMO-12 a échoué : la page ne répondait pas. Relance.",
        "DEMO-12 a échoué car la page ne répondait pas, relance vite.",
        "La page est corrigée. Relance DEMO-12.",
        "Si l'envoi est refusé, relance DEMO-12.",
        "Si la revue échoue, relance sans attendre.",
        "DEMO-12 attend. Si un test échoue, relance sans attendre.",
        "DEMO-12 a échoué. Si la panne est passée, réessaie.",
        "DEMO-12 a échoué. La panne est passée. Réessaie.",
        "DEMO-12 est bloquée. L'agent s'est arrêté, relance sans attendre.",
        "DEMO-12 est prête. Renvoie la page en revue.",
        "DEMO-12 est prête. Tu fusionnes ?",
        "DEMO-12 a échoué. J'ai corrigé le fichier. Tu peux la relancer.",
        "DEMO-12 est prête. Tu fusionnes la page ?",
        // What still fails is not always what is tried again, and what no longer fails never is.
        "DEMO-12 est en conflit. Si le conflit bloque encore, relance.",
        "DEMO-12 a échoué. Si la page ne plante plus, relance.",
        "DEMO-12 a échoué. Dès que la page n'est plus bloquée, relance.",
        "DEMO-12 est prête. Le correctif est bon. Tu fusionnes dans la soirée ?",
        "DEMO-12 a échoué. Si la page répond, relance.",
    ]);
}

#[test]
fn a_key_or_a_command_written_out_is_held_back_whatever_stands_beside_it() {
    let _w = world();
    for start in ["", "Si l'envoi est refusé, ", "Si la page ne s'affiche pas, ", "Le formulaire est vide : ", "Il a corrigé la page, "] {
        for ask in ["appuie sur ctrl+r.", "fais Ctrl+R sur DEMO-12.", "lance board retry DEMO-12.", "tape herdr-projects approve DEMO-12."] {
            held(&[&format!("{start}{ask}")]);
        }
    }
}
