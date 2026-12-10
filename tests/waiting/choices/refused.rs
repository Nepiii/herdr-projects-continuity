//! A correction that `tell` refuses to a task that is open is added to its description, once: it reads it as it starts or
//! goes on.
use super::correct::{after, chose, queued, relu, told, working, WORDS};
use super::EX4;
use crate::common;
use common::pilot::{ok, refused};
use common::*;
use serde_json::{json, Value};
use sw::json::*;
use sw::store::tasks::patch;

fn noted_in(id: &str) -> usize { task(id).s("description").matches(WORDS).count() }
/// How often it reached the task: its agent's prompts, its inbox, its description.
fn ways(w: &World, id: &str) -> [usize; 3] { [told(w, id).iter().filter(|p| p.contains(WORDS)).count(), queued(id).matches(WORDS).count(), noted_in(id)] }

#[test]
fn a_task_after_it_that_waits_for_a_pick_has_it_in_its_description_once_and_the_command_says_so() {
    let w = world();
    let (id, sha) = chose(&w);
    let d = working(&w, "Waits for a pick");
    after(&d, &id);
    patch(&d, |t| { t.put("stage", "pick"); t.put("description", "What to do."); }).unwrap();
    let said = ok(&["choix", "corriger", &id, "1", WORDS]);
    assert!(said.contains(&format!("{} (ajoutée à sa description)", short(&d))), "{said}");
    let t = task(&d);
    assert!(t.s("description").starts_with("What to do.\n\n") && t.s("stage") == "pick");
    for x in [WORDS, EX4, "oui", "EX4 contredit la règle 3", sha.as_str(), id.as_str()] { assert!(t.s("description").contains(x), "{x}"); }
    // Once: not again when the same words come again.
    let text = t.s("description").split_once("\n\n").unwrap().1.to_string();
    sw::actions::correct::tell_after(&d, &text).unwrap();
    assert_eq!(noted_in(&d), 1);
}

#[test]
fn the_corrected_task_the_same_and_its_answer_is_kept() {
    let w = world();
    let (id, sha) = chose(&w);
    patch(&id, |t| { t.put("stage", "pick"); }).unwrap();
    let said = ok(&["choix", "corriger", &id, "1", WORDS]);
    assert!(said.contains("ajoutée à sa description"), "{said}");
    assert!(noted_in(&id) == 1 && task(&id).s("description").contains(&sha) && relu(&id).s("reponse") == "corriger");
}

#[test]
fn a_description_that_cannot_be_written_fails_the_command_and_the_line_stays() {
    let w = world();
    let (id, _) = chose(&w);
    patch(&id, |t| { t.put("stage", "pick"); }).unwrap();
    let before = task(&id);
    let (there, go) = (std::sync::mpsc::channel(), std::sync::mpsc::channel::<()>());
    let holds = { let id = id.clone(); std::thread::spawn(move || sw::store::files::with_task_lock(&id, 0, || { there.0.send(()).unwrap(); go.1.recv().unwrap(); Ok(()) }).map_err(|e| e.msg)) };
    there.1.recv().unwrap();
    assert!(refused(&["choix", "corriger", &id, "1", WORDS]).contains("busy"));
    go.0.send(()).unwrap();
    holds.join().unwrap().unwrap();
    assert_eq!((task(&id), relu(&id)), (before, Value::Null));
}

#[test]
fn on_every_stage_an_open_task_gets_it_one_way_with_or_without_an_agent_and_in_a_step_of_the_board() {
    for main in [false, true] {
        for stage in sw::store::files::STAGES.iter().filter(|s| **s != "done") {
            for how in ["agent", "none", "step"] {
                let w = world();
                let (id, _) = chose(&w);
                let x = if main { id.clone() } else { let d = working(&w, "After it"); after(&d, &id); d };
                patch(&x, |t| {
                    t.put("stage", *stage);
                    if how == "none" { t.put("link", json!({ "socket": t.at("link").at("socket") })); }
                    if how == "step" { t.put("runner", sw::store::files::marker()); }
                }).unwrap();
                let said = ok(&["choix", "corriger", &id, "1", WORDS]);
                let got = ways(&w, &x);
                assert_eq!(got.iter().sum::<usize>(), 1, "{main} {stage} {how}: {got:?} {said}");
                assert_eq!(said.contains("ajoutée à sa description"), got[2] == 1, "{main} {stage} {how}: {said}");
                assert_eq!(relu(&id).s("reponse"), "corriger");
            }
        }
    }
}

#[test]
fn a_done_or_archived_task_after_it_gets_nothing_in_its_description() {
    let w = world();
    let (id, _) = chose(&w);
    let (a, b) = (w.add("Done"), w.add("Archived"));
    for x in [&a, &b] { after(x, &id); }
    patch(&a, |t| { t.put("stage", "done"); }).unwrap();
    ok(&["archive", &b]);
    let was = [task(&a), task(&b)];
    ok(&["choix", "corriger", &id, "1", WORDS]);
    for x in [&a, &b] { assert!(sw::actions::correct::tell_after(x, "Late words.").is_err()); }
    assert_eq!([task(&a), task(&b)], was);
}
