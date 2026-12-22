//! The guard on a coordinator's last message (coordinator/aim.rs), on whole families of sentences where a script, a
//! service or a person stands beside a task (review rounds 1 and 3): whatever is started again first, and however the
//! task is joined to it, a request that names the task is held back; "la" never stands for a masculine word; and a
//! script passes whoever's it is said to be ("ton script", "votre service").
use crate::common;
use common::*;
use sw::coordinator::ask_guard::asks_board_action;

/// What is run and is no task: with an article, whether "la" may stand for it, or a file's name, or a person.
const RUN_LE: [&str; 9] = ["script", "service", "serveur", "programme", "installeur", "import", "export", "minuteur", "workflow"];
const RUN_LA: [&str; 4] = ["sauvegarde", "application", "synchronisation", "app"];
const ASKS: [&str; 5] = ["Relance", "Tu peux relancer", "Il faut que tu relances", "Tu relances", "DEMO-13 est fusionnée : relance"];

fn with(det: &str, noun: &str) -> String {
    let vowel = noun.starts_with(['a', 'e', 'i', 'o', 'u']);
    match det { "le" | "la" if vowel => format!("l'{noun}"), "ta" if vowel => format!("ton {noun}"), _ => format!("{det} {noun}") }
}
/// The sentences of `all` the guard judges otherwise than `held` says.
fn wrong(all: Vec<String>, held: bool) -> Vec<String> { all.into_iter().filter(|m| asks_board_action(m).is_some() != held).collect() }

#[test]
fn a_task_named_after_a_script_a_service_or_a_person_is_still_asked_for() {
    let _w = world();
    let mut first: Vec<String> = RUN_LE.iter().flat_map(|n| [with("le", n), with("ton", n)]).chain(RUN_LA.iter().map(|n| with("la", n))).collect();
    first.extend(["agrandir.sh", "bash agrandir.sh", "vm/disque/agrandir.sh", "le script agrandir.sh", "Alice"].map(String::from));
    let mut all = vec![];
    for ask in ASKS { for run in &first { for join in [", puis", " puis", " et", ", et", ", ensuite", " ; puis", ". Puis", ". Ensuite", ", et ensuite", ", puis aussi"] { for task in ["DEMO-12", "la tâche DEMO-12", "la revue de DEMO-12"] {
        all.push(format!("{ask} {run}{join} {task}."));
    } } } }
    let wrong = wrong(all, true);
    assert!(wrong.is_empty(), "{} should be held back, such as {:#?}", wrong.len(), &wrong[..wrong.len().min(8)]);
}

#[test]
fn la_never_stands_for_a_masculine_word_nor_le_for_a_feminine_one() {
    let _w = world();
    let mut all = vec![];
    for (det, nouns, other) in [("le", &RUN_LE[..], "la"), ("la", &RUN_LA[..], "le")] { for noun in nouns { for said in ["est corrigé", "a redémarré", "tourne de nouveau"] { for join in [". Tu", ", tu", " ; tu"] {
        all.push(format!("DEMO-12 a échoué. {} {said}{join} peux {other} relancer.", with(det, noun)));
    } } } }
    let wrong = wrong(all, true);
    assert!(wrong.is_empty(), "{} should be held back, such as {:#?}", wrong.len(), &wrong[..wrong.len().min(8)]);
}

#[test]
fn a_script_or_a_service_passes_whoevers_it_is() {
    let _w = world();
    let mut all = vec![];
    for (dets, nouns) in [(["le", "ton", "mon", "votre", "notre", "ce", "leur"], &RUN_LE[..]), (["la", "ta", "sa", "votre", "notre", "la même", "leur"], &RUN_LA[..])] { for det in dets { for noun in nouns { for ask in ["Tu peux relancer", "Relance"] {
        all.push(format!("DEMO-12 est fusionnée. {ask} {} sans risque.", with(det, noun)));
    } } } }
    for det in ["les", "tes", "vos", "nos", "ces", "tous tes"] { for noun in ["scripts", "services", "sauvegardes"] { all.push(format!("DEMO-12 est fusionnée. Tu peux relancer {det} {noun} sans risque.")); } }
    all.push("DEMO-12 est fusionnée. Tu peux relancer ton script agrandir.sh sans risque.".into());
    let wrong = wrong(all, false);
    assert!(wrong.is_empty(), "{} should pass, such as {:#?}", wrong.len(), &wrong[..wrong.len().min(8)]);
}
