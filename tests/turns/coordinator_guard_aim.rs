//! The guard on a coordinator's last message (coordinator/aim.rs): a verb that is an order, a present and a noun
//! ("relance", "renvoie", "termine"…) holds a message back only when it is said to the human and aims at the board. Said of
//! someone else, of a script or a customer, named or quoted, it passes; the real requests beside each case are held back.
use crate::common;
use common::*;
use proptest::prelude::*;
use sw::coordinator::ask_guard::{asks_all, asks_board_action};

/// A mail summed up by a project's coordinator, with a task named elsewhere in the message (22/12/2026, names changed).
const MAIL: &str = "Rien à corriger en urgence sur ce dossier : Alice ne te pose pas de question et renvoie Bob vers Chloé. En revanche, j'ai trouvé des instructions liées à aucun dossier.\n\nJ'ai ajouté DEMO-12 pour les relier.";
/// A script of the disk the human may start again, in a message that speaks of a task further on (22/12/2026).
const SCRIPT: &str = "La réparation est prête : lance cette commande dans un terminal de ton Mac.\n\n```sh\nbash agrandir.sh\n```\n\nJ'ai relu ce script. Aucune sauvegarde ne tourne en ce moment. Tu peux le relancer sans risque s'il s'arrête.\n\nLa tâche DEMO-12 suit la place du disque.";

fn pass(all: &[&str]) {
    let wrong: Vec<_> = all.iter().filter(|m| !asks_all(m).is_empty()).collect();
    assert!(wrong.is_empty(), "should pass: {wrong:#?}");
}
fn held(all: &[&str]) {
    let wrong: Vec<_> = all.iter().filter(|m| asks_board_action(m).is_none()).collect();
    assert!(wrong.is_empty(), "should be held back: {wrong:#?}");
}

#[test]
fn a_mail_summed_up_with_someone_else_as_the_subject_passes() {
    let _w = world();
    pass(&[
        MAIL,
        "DEMO-12 avance. Alice répond à ta question et renvoie Bob vers Chloé.",
        "DEMO-12 avance. Dans son mail, Alice te renvoie vers Chloé.",
        "DEMO-12 avance. Bob a lu le devis, puis relance Chloé pour la date.",
        "DEMO-12 avance : la cliente valide le texte et termine sa relecture demain.",
        "DEMO-12 avance. Elle confirme la date, relance Bob et termine le dossier.",
        "Pour DEMO-12, Bob ne pose pas de question et approuve la maquette.",
        // The board, a script or an agent does it.
        "DEMO-12 attend son relecteur, et le board réessaie dans 3 min.",
        "DEMO-12 est en ligne : son script arrête et relance lui-même ses minuteurs.",
        "DEMO-12 est en ligne : son script tck-12-01 relance lui-même ses minuteurs.",
        "DEMO-12 est fusionnée : le push ne relance plus une CI déjà passée.",
        "L'agent de DEMO-12 : il garde son build, avec un contrôle qui le vérifie, puis termine et passe en revue.",
        "L'agent le cite dans le rapport de DEMO-12, puis renvoie la tâche en revue.",
        "J'ai prévenu l'agent de DEMO-12 pour qu'il déclare le découpage et relance ses preuves.",
    ]);
    // The same people named beside a real request.
    held(&[
        "Alice ne te pose pas de question. Relance DEMO-12.",
        "Alice a répondu : relance DEMO-12.",
        "Alice a répondu, relance la revue de DEMO-12.",
        "DEMO-12 est prête et Alice a validé : approuve-la.",
        "Jean, relance DEMO-12.",
        "DEMO-12 est prête, puis approuve.",
        "Le check de DEMO-12 est vert, puis approuve.",
        "Alice lit le mail. Tu relances DEMO-12 ?",
        "DEMO-12 attend : sur le board, relance la revue.",
        "DEMO-12 a échoué, cette fois relance la revue.",
        "DEMO-12 a échoué, une dernière fois relance la revue.",
    ]);
}

#[test]
fn a_verb_aimed_at_a_script_a_command_or_a_person_passes() {
    let _w = world();
    pass(&[
        SCRIPT,
        "DEMO-12 est fusionnée.\n\nJ'ai relu ce script. Tu peux le relancer sans risque.",
        "DEMO-12 est fusionnée.\n\nLa sauvegarde s'est arrêtée à 3 h. Tu peux la relancer sans risque.",
        "DEMO-12 est fusionnée. Si le service s'arrête, tu peux le relancer depuis ton terminal.",
        "DEMO-12 est fusionnée. Les deux tests de l'installation sont corrigés. Tu peux relancer la même commande sur le Mac.",
        "DEMO-12 est fusionnée. L'app est en pause depuis hier. Règle le paiement, puis relance le projet.",
        "DEMO-12 est fusionnée. Les nouveaux chiffres sont en ligne. Relance encore une fois les contrôles de mai et de juin.",
        "DEMO-12 attend sa réponse. Tu peux relancer Alice demain.",
        "DEMO-12 attend sa réponse. Relance Alice.",
        "DEMO-12: it will complete the proof, rerun Vercel, and merge if everything passes.",
        "DEMO-12 attend sa réponse. Je renvoie Bob vers Chloé ?",
    ]);
    held(&[
        // A pronoun that stands for the task, near or far, and a script named before the task.
        "DEMO-12 a échoué. Tu peux la relancer sans risque.",
        "DEMO-12 a échoué. Les tests passent en local. Tu peux la relancer sans risque.",
        "J'ai relu ce script. DEMO-12 a échoué. Tu peux la relancer sans risque.",
        "J'ai relu ce script. Tu peux relancer DEMO-12 sans risque.",
        "La revue a échoué. Tu peux la relancer sans risque.",
        "DEMO-12 est prête. Cette fois, la recette est bonne. Tu l'approuves sans attendre.",
        // Nothing says what: the whole message does.
        "DEMO-12 a échoué. Les tests passent en local. Tu peux relancer sans risque.",
        "DEMO-12 a échoué. J'ai relu ce script. Relance-la.",
        "DEMO-12 est prête. J'ai relu ce script. Approuve.",
        "DEMO-12 a échoué. Tu peux relancer son agent.",
        "J'ai relu ce script. Tu peux relancer sa revue sans risque.",
    ]);
}

#[test]
fn a_verb_named_as_a_noun_or_a_command_or_quoted_passes() {
    let _w = world();
    pass(&[
        "DEMO-12 reste bloquée, et une nouvelle relance échouerait de la même façon.",
        "Je n'ai pas relancé DEMO-12, parce que la relance échouerait au même endroit.",
        "DEMO-12 : relance automatique d'un contrôle après la relecture.",
        "Relance : j'ai relancé DEMO-12 avec une consigne.",
        "`approve` est refusé, puisque la tâche DEMO-12 n'attend plus d'approbation.",
        "J'ai relancé DEMO-12, le build du ticket, avec board retry.",
        "DEMO-12 : relancée avec board retry, elle est « working ».",
        "Le board a refusé que j'approuve DEMO-12 : « refused in an autopilot wake: approve DEMO-12. It is the human's now ».",
        "DEMO-12 laissait passer de vraies demandes, comme « tu approuves depuis le board ».",
        "DEMO-12 : la garde a bloqué mon message, qui citait une phrase du type « tu approuves depuis le board ».",
        "DEMO-12 : des tests rejoueront de vraies demandes comme « relance DEMO-13. » et « approuve-la ».",
        // A quote with no verb of the board in it is read as before: what is at stake, and who the verb is said of.
        "Je renvoie DEMO-12 compléter le fichier, avec « facturation » en technique ?",
        "Dans le mail de DEMO-12, « hier » renvoie à la démo du 16/12.",
        "À vérifier de ton côté : la ligne d'état de DEMO-12 parle encore de relancer la session.",
    ]);
    held(&[
        "DEMO-12 attend ta relance.",
        "Il faut une relance de ta part sur DEMO-12.",
        "DEMO-12 a échoué. Fais la relance.",
        "DEMO-12 attend : tape « herdr-projects retry DEMO-12 » dans ton terminal.",
        "Sur DEMO-12, appuie sur « Ctrl+R ».",
        "DEMO-12 est en attente. Tape « approuve DEMO-12 » dans le board.",
        "Tape : « approuve DEMO-12 ».", "Tape dans le board « approuve DEMO-12 ».", "Tape simplement « approuve DEMO-12 ».",
        "Approuve « DEMO-12 ».",
        "Le board a dit « its review failed » : relance DEMO-12.",
        "Le board a dit « its review failed. It waits » : relance DEMO-12.",
        "Une guillemet « jamais fermée ici. Relance DEMO-12.",
        "J'ai relancé DEMO-13 avec board retry, relance DEMO-12.",
        // A key asked for, with what the task does after it.
        "S'il passe : il te suffira de faire Ctrl+R sur DEMO-12 pour qu'elle le relance et fusionne.",
        "Pour finir DEMO-12, il te suffit de faire Ctrl+R.",
    ]);
}

/// Review round 1: a thing named between the task and the pronoun does not take its place, unless it is one that is run
/// (a script, a service…); and a script said by its file name is no more the board's than "le script".
#[test]
fn a_pronoun_stands_for_the_task_unless_something_that_is_run_is_named_after_it() {
    let _w = world();
    held(&[
        "DEMO-12 s'est arrêtée. La machine a redémarré. Tu peux la relancer sans risque.",
        "DEMO-12 a échoué. La panne est passée, tu peux la relancer.",
        "DEMO-12 a échoué. La limite d'usage est levée. Tu peux la relancer maintenant.",
        "DEMO-12 et DEMO-13 ont échoué. Les tests sont corrigés. Tu peux les relancer.",
        "DEMO-12 a échoué. Le contrôle a dépassé son délai. Tu peux le relancer ?",
        "DEMO-12 a échoué. J'ai corrigé agrandir.sh. Tu peux la relancer sans risque.",
        "DEMO-12 et DEMO-13 ont échoué. J'ai corrigé agrandir.sh. Tu peux les relancer.",
        "DEMO-12 est prête. La sauvegarde est passée. Tu peux la fusionner sans risque.",
        // A task named by what it builds: the script or the export is the task's.
        "Tu peux relancer l'import DEMO-12.",
        "Relance l'export DEMO-12.",
        "Tu relances l'export (DEMO-12) ?",
        "Relance le workflow de revue de DEMO-12.",
        "Relance les jobs de contrôle de DEMO-12 et DEMO-13.",
        "Tu peux relancer agrandir.sh puis DEMO-12.",
        "DEMO-12 est prête. Renvoie l'import en revue.",
        "DEMO-12 est prête. Approuve l'import.",
        "Tu approuves l'import DEMO-12.",
        "Approuve le script de DEMO-12.",
        "J'ai relu ce script, DEMO-12 a échoué, tu peux la relancer sans risque.",
    ]);
    pass(&[
        "DEMO-12 est fusionnée. Tu peux relancer agrandir.sh sans risque.",
        "DEMO-12 est fusionnée. Tu peux relancer ~/vm/disque/agrandir.sh sans risque.",
        "DEMO-12 est fusionnée : tu peux relancer agrandir.sh sans risque.",
        "DEMO-12 est fusionnée. Relance agrandir.sh.",
        "DEMO-12 est fusionnée. Tu peux relancer bash agrandir.sh sans risque.",
        "DEMO-12 est fusionnée. Tu peux relancer « agrandir.sh » sans risque.",
        "DEMO-12 est fusionnée. Tu peux relancer vm/board-sync.sh sans risque.",
        "DEMO-12 est fusionnée. J'ai relu agrandir.sh. Tu peux le relancer sans risque.",
        "DEMO-12 est fusionnée. J'ai relu agrandir.sh et verifier.py. Tu peux les relancer sans risque.",
        "DEMO-12 est fusionnée. Tu peux relancer le script sans risque.",
        "DEMO-12 est fusionnée. Tu peux relancer ce même script agrandir.sh sans risque.",
        "DEMO-12 est fusionnée ; j'ai relu ce script, tu peux le relancer sans risque.",
    ]);
}

/// What may stand between the task and "la relancer" without being what is started again.
#[test]
fn whatever_else_is_named_between_the_task_and_the_pronoun_the_request_is_held_back() {
    let _w = world();
    let things = ["panne", "machine", "limite", "mémoire", "connexion", "cause", "recette", "migration", "clé", "version"];
    let said = ["est passée", "a changé", "est réglée depuis hier", "ne bloque plus rien"];
    let mut all = vec![];
    for thing in things { for said in said { for join in [". Tu", ", tu", " ; tu"] {
        all.push(format!("DEMO-12 a échoué. La {thing} {said}{join} peux la relancer sans risque."));
    } } }
    held(&all.iter().map(String::as_str).collect::<Vec<_>>());
}

const WHO: [&str; 5] = ["Alice", "Bob", "Chloé", "Zoé", "Karim"];
const ACTS: [&str; 5] = ["ne te pose pas de question", "te remercie", "lui répond demain", "a lu le mail", "ne valide pas la maquette"];
const VERBS: [&str; 7] = ["relance", "renvoie", "approuve", "réessaie", "termine", "lance", "fusionne"];
const BOARD: [&str; 5] = ["DEMO-12", "la revue", "la tâche", "la revue de DEMO-12", "l'agent de DEMO-12"];

/// Whoever is the subject, whatever they do first, the verb after "et" or "puis" is theirs; the same verb at the start
/// of the next sentence is an order to the human.
#[test]
fn a_verb_that_shares_its_subject_with_a_person_passes_and_the_same_verb_as_an_order_is_held_back() {
    let _w = world();
    let config = ProptestConfig { cases: 400, failure_persistence: None, max_shrink_iters: 200, ..ProptestConfig::default() };
    let mut runner = proptest::test_runner::TestRunner::new_with_rng(config, proptest::test_runner::TestRng::from_seed(proptest::test_runner::RngAlgorithm::ChaCha, &[31; 32]));
    let any = |of: &[&'static str]| prop::sample::select(of.to_vec());
    let r = runner.run(&(any(&WHO), any(&ACTS), any(&["et", "puis", ", puis", "et puis"]), any(&VERBS), any(&BOARD)), |(who, acts, join, verb, on)| {
        let m = format!("DEMO-12 avance. {who} {acts} {join} {verb} {on}.").replace(" ,", ",");
        prop_assert!(asks_board_action(&m).is_none(), "should pass: {m}");
        if verb != "lance" {
            let up = verb[..1].to_uppercase() + &verb[1..];
            let m = format!("DEMO-12 avance. {who} {acts}. {up} {on}.");
            prop_assert!(asks_board_action(&m).is_some(), "should be held back: {m}");
        }
        Ok(())
    });
    if let Err(e) = r { panic!("{e}"); }
}
