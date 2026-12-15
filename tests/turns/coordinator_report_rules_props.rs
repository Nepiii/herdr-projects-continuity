//! The guard on a coordinator's last message (coordinator/ask_guard.rs), on the families of sentences that describe the
//! human's part, a rule or a fix: a real request inside them ("dont tu dois approuver", "il ne reste qu'à toi de",
//! "si c'est à toi, tu relances DEMO-24") is still held back, whatever frame it stands in; and so is "tu approuves"
//! said to the human in the present, whatever follows it ("tu approuves depuis la notification").
use crate::common;
use common::*;
use proptest::prelude::*;
use sw::coordinator::ask_guard::asks_all;

/// A frame that only describes: a relative clause, what is the human's alone, the rule of when it is theirs.
const FRAMES: [&str; 8] = ["Il reste DEMO-24, dont {}.", "Voici DEMO-24 où {}.", "Si c'est à toi, {}.", "Quand c'est vraiment à toi, {}.", "Le board l'a réservée à toi, {}.", "DEMO-24 n'appartient qu'à toi : {}.", "Avec DEMO-24, quand c'est à toi, {}.", "Lorsque c'est bien à toi, {}."];
/// A real request to the human, said in the second person.
const ASKS: [&str; 10] = ["tu dois approuver la revue", "tu dois relancer DEMO-24", "tu devras approuver sa revue", "tu peux relancer la revue", "tu relances DEMO-24", "tu approuves DEMO-24", "tu la relances (DEMO-24)", "tu approuves sa revue", "tu fusionnes DEMO-24", "tu renvoies la revue à son agent"];
/// The verbs of the board in the present, and how the human would act with them, with no task to act on.
const VERBS: [&str; 5] = ["approuves", "relances", "renvoies", "fusionnes", "termines"];
const HOW: [&str; 5] = ["depuis la notification hors du board", "par une notification hors du board", "avec la façon d'approuver", "en un seul geste", "hors du board, depuis ton téléphone"];
/// Frames that speak of the fix or the rule: "tu <verbe>" in them still asks.
const SAYS: [&str; 5] = ["Avec DEMO-24, {}.", "Le correctif de DEMO-24 fait que {}.", "Avec DEMO-24, quand c'est vraiment à toi, {}.", "Désormais, avec DEMO-24, {}.", "DEMO-24 change une chose : {}."];

/// Words that may stand between "tu <verbe>" and the task, or nothing.
const BETWEEN: [&str; 8] = ["", "maintenant ", "vite ", "toi-même ", "aujourd'hui ", "directement ", "une dernière fois ", "donc "];
/// Ordinary requests said in the present, with any word before the task or no task at all, and "attend ton accord" in a
/// clause of cause: held back before this task, held back still (review 4).
const PLAIN: [&str; 8] = ["Tu {v} {b}DEMO-24.", "Quand c'est à toi, tu {v} {b}DEMO-24.", "DEMO-24 est prête : tu {v}.", "DEMO-24 : tu {v}, puis je fusionne.", "Tu {v} {b}DEMO-24 depuis le board.", "DEMO-24 est en pause car elle attend ton accord pour {i}.", "Je bloque sur DEMO-24 parce qu'elle attend ton accord pour {i}.", "DEMO-24 attend ton accord, puisqu'elle doit {i}."];
const INF: [&str; 5] = ["approuver", "relancer", "renvoyer", "fusionner", "terminer"];

fn runner(cases: u32) -> proptest::test_runner::TestRunner {
    let config = ProptestConfig { cases, failure_persistence: None, max_shrink_iters: 200, ..ProptestConfig::default() };
    proptest::test_runner::TestRunner::new_with_rng(config, proptest::test_runner::TestRng::from_seed(proptest::test_runner::RngAlgorithm::ChaCha, &[26; 32]))
}

#[test]
fn a_real_request_inside_a_frame_that_describes_is_still_held_back() {
    let _w = world();
    let r = runner(300).run(&(prop::sample::select(FRAMES.to_vec()), prop::sample::select(ASKS.to_vec())), |(frame, ask)| {
        let m = frame.replace("{}", ask);
        prop_assert!(!asks_all(&m).is_empty(), "should be held back: {m}");
        Ok(())
    });
    if let Err(e) = r { panic!("{e}"); }
    for v in ["d'approuver", "de relancer", "de fusionner", "de renvoyer la revue de"] {
        let m = format!("Il ne reste qu'à toi {v} DEMO-24.");
        assert!(!asks_all(&m).is_empty(), "should be held back: {m}");
    }
}

#[test]
fn an_ordinary_request_in_the_present_or_in_a_clause_of_cause_is_still_held_back() {
    let _w = world();
    let r = runner(400).run(&(prop::sample::select(PLAIN.to_vec()), 0..VERBS.len(), prop::sample::select(BETWEEN.to_vec())), |(form, i, b)| {
        let m = form.replace("{v}", VERBS[i]).replace("{i}", INF[i]).replace("{b}", b);
        prop_assert!(!asks_all(&m).is_empty(), "should be held back: {m}");
        Ok(())
    });
    if let Err(e) = r { panic!("{e}"); }
}

#[test]
fn tu_approuves_said_to_the_human_in_the_present_asks_whatever_follows_it() {
    let _w = world();
    let r = runner(300).run(&(prop::sample::select(SAYS.to_vec()), prop::sample::select(VERBS.to_vec()), prop::sample::select(HOW.to_vec())), |(says, verb, how)| {
        let m = says.replace("{}", &format!("tu {verb} {how}"));
        prop_assert!(!asks_all(&m).is_empty(), "should be held back: {}", m);
        Ok(())
    });
    if let Err(e) = r { panic!("{e}"); }
}
