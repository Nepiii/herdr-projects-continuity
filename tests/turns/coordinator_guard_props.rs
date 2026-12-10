//! The guard on a coordinator's last message (coordinator/ask_guard.rs), on whole families of sentences drawn at random
//! (APP-18, review rounds 1 and 2): whatever a first clause says of an agent or a task, in whatever verb, a request
//! after its comma is still held back; and a request joined by any linking word to "rien à faire", "aucune action" or
//! "pas besoin" is held back too, and so is one after any word between the comma and it ("maintenant", "now"). What
//! the coordinator or an agent does, joined the same way, still passes.
use crate::common;
use common::*;
use proptest::prelude::*;
use sw::coordinator::ask_guard::asks_board_action;

/// Who a first clause speaks of.
const WHO: [&str; 10] = ["L'agent", "Son agent", "Il", "Elle", "DEMO-12", "The agent", "It", "He", "Its agent", "TLS-85"];
/// What it says of them: the verbs a list of words cannot hold all of, past, state, reflexive, English, and any word.
fn said() -> impl Strategy<Value = String> {
    prop_oneof![
        prop::sample::select(vec!["a fini", "s'est arrêté", "s'est arrêtée", "bloque", "plante", "a échoué", "est prête", "attend", "finished", "stopped", "failed", "is stuck", "crashed", "tourne en rond", "ne répond plus", "vient de finir", "a planté sa CI"]).prop_map(str::to_string),
        "[a-z]{3,10}",
        ("[a-z]{3,10}", "[a-z]{3,10}").prop_map(|(a, b)| format!("{a} {b}")),
    ]
}
/// A request to the human for an action of the board, that names a task, its review or a key (a bare "relance-la" in a
/// message that names none is let through, as it was: the guard's first residual case).
const ASKS: [&str; 12] = ["relance la revue", "relance DEMO-12", "relance-la dans le board", "approuve sa revue", "approuve DEMO-12", "tape ctrl+r", "tape ctrl+r sur DEMO-12", "renvoie la revue", "retry the review", "approve DEMO-12", "press ctrl+r", "fusionne DEMO-12"];
/// What says that nothing is asked, in a clause of its own.
const NOTHING: [&str; 8] = ["Rien à faire de son côté", "Rien à faire pour l'agent", "Aucune action de l'agent", "Pas besoin de ta décision pour DEMO-12", "DEMO-12 n'a pas besoin de ta décision", "Rien n'est demandé sur DEMO-12", "Nothing to do for the agent", "No need for your decision on DEMO-12"];
/// The words that join the request to it.
const JOIN: [&str; 10] = [" et ", ", ", " puis ", " ; ", " : ", " and ", " then ", ", mais ", " et ensuite ", " sauf : "];

fn runner(cases: u32) -> proptest::test_runner::TestRunner {
    let config = ProptestConfig { cases, failure_persistence: None, max_shrink_iters: 200, ..ProptestConfig::default() };
    proptest::test_runner::TestRunner::new_with_rng(config, proptest::test_runner::TestRng::from_seed(proptest::test_runner::RngAlgorithm::ChaCha, &[18; 32]))
}

#[test]
fn whatever_a_first_clause_says_of_an_agent_or_a_task_a_request_after_its_comma_is_held_back() {
    let _w = world();
    let r = runner(600).run(&(prop::sample::select(WHO.to_vec()), said(), prop::sample::select(ASKS.to_vec()), prop::bool::ANY), |(who, said, ask, dot)| {
        let m = format!("{who} {said}, {ask}{}", if dot { "." } else { "" });
        prop_assert!(asks_board_action(&m).is_some(), "should be held back: {m}");
        Ok(())
    });
    if let Err(e) = r { panic!("{e}"); }
}

/// What may stand between the comma and the request: nothing, a linking word, or any word that is no one doing it.
fn lead() -> impl Strategy<Value = String> {
    prop_oneof![
        Just(String::new()),
        prop::sample::select(vec!["maintenant ", "now ", "alors ", "donc ", "du coup ", "à présent ", "please ", "so ", "ensuite ", "puis maintenant ", "maintenant, "]).prop_map(str::to_string),
        "[a-z]{3,10}".prop_filter("no one doing it", |w| !["elle", "elles", "ils", "she", "they", "agent"].contains(&w.as_str())).prop_map(|w| format!("{w} ")),
    ]
}

#[test]
fn whatever_stands_between_the_comma_and_a_request_behind_an_agent_it_is_held_back() {
    let _w = world();
    let r = runner(600).run(&(prop::sample::select(WHO.to_vec()), said(), lead(), prop::sample::select(ASKS.to_vec())), |(who, said, lead, ask)| {
        let m = format!("{who} {said}, {lead}{ask}.");
        prop_assert!(asks_board_action(&m).is_some(), "should be held back: {m}");
        Ok(())
    });
    if let Err(e) = r { panic!("{e}"); }
}

#[test]
fn a_request_joined_by_any_word_to_nothing_to_do_or_no_need_is_held_back() {
    let _w = world();
    let r = runner(400).run(&(prop::sample::select(NOTHING.to_vec()), prop::sample::select(JOIN.to_vec()), prop::sample::select(ASKS.to_vec())), |(nothing, join, ask)| {
        let m = format!("{nothing}{join}{ask}.");
        prop_assert!(asks_board_action(&m).is_some(), "should be held back: {m}");
        Ok(())
    });
    if let Err(e) = r { panic!("{e}"); }
}

#[test]
fn what_an_agent_does_after_a_comma_and_nothing_asked_joined_to_a_report_still_pass() {
    let _w = world();
    for who in ["L'agent", "Il", "Son agent"] { for does in ["met sa branche à jour, lance la CI, puis termine pour la revue", "réécrit la fiche, relance la CI, puis termine pour la revue", "relance ses tests, puis pousse sa branche"] {
        let m = format!("Sur DEMO-12 : {who} {does}.");
        assert_eq!(asks_board_action(&m), None, "should pass: {m}");
    } }
    for nothing in NOTHING { for join in [" et ", ", ", " : "] { for done in ["je l'ai débloquée moi-même", "l'agent relance la CI", "j'ai relancé DEMO-12"] {
        let m = format!("{nothing}{join}{done}.");
        assert_eq!(asks_board_action(&m), None, "should pass: {m}");
    } } }
}
