//! A correction reaches the tasks of another machine that are after the corrected one: they ask for it with the waits'
//! own request, since they are the ones that name that machine (`--after vm-yew:ela/3`).
use super::correct::{after, chose, queued, told, working, WORDS};
use super::EX4;
use crate::common;
use crate::far::Far;
use common::pilot::ok;
use common::*;
use serde_json::{json, Value};
use sw::after::far_ask::far_pass;
use sw::json::*;
use sw::store::tasks::patch;

/// What the machine of a corrected task answers for it, and the same with another id, as `vm-yew` has it.
fn corrected(w: &World, id: &str) -> Value {
    let _ = w;
    sw::remote::door("after", &json!({ "refs": [id] })).unwrap().arr("tasks")[0].clone()
}
fn as_ela(a: &Value) -> Value { let mut a = a.clone(); for k in ["id", "name", "ref"] { a[k] = json!("ela/3"); } a["edges"] = json!({ "ela/3": [] }); a["names"] = json!({ "ela/3": "ELA-3" }); a }
fn says(far: &Far, tasks: &[Value]) { far.answers("vm-yew", "after", &json!({ "ok": true, "host": "vm-yew", "tasks": tasks })); }
fn far_world() -> (World, Far) {
    let w = world_with(Opts { repo: true, settings: json!({ "board.machines": "vm-yew" }), ..Default::default() });
    let far = Far::new(&w.base);
    (w, far)
}

#[test]
fn the_door_hands_over_the_corrections_of_a_task_and_no_other_answer() {
    let (w, _far) = far_world();
    let (id, sha) = chose(&w);
    assert_eq!(corrected(&w, &id).arr("corrections").len(), 0);
    ok(&["choix", "corriger", &id, "1", WORDS]);
    let a = corrected(&w, &id);
    let all = a.arr("corrections");
    assert_eq!(all.len(), 1);
    for x in [WORDS, EX4, sha.as_str(), id.as_str()] { assert!(all[0].s("text").contains(x), "{x}: {a}"); }
    assert!(all[0].b("key"));
}

#[test]
fn the_open_tasks_of_another_machine_after_it_are_told_once_and_the_done_the_archived_and_the_others_are_not() {
    let (w, far) = far_world();
    let (id, _) = chose(&w);
    let open = as_ela(&corrected(&w, &id));
    says(&far, &[open.clone()]);
    let (at_work, done, put_away, other) = (working(&w, "At work"), w.add("Done"), w.add("Put away"), w.add("Other"));
    for x in [&at_work, &done, &put_away] { after(x, "vm-yew:ela/3"); }
    let waits = w.add("Waits");
    ok(&["delegate", &waits, "--after", "vm-yew:ela/3"]);
    let todo = w.add("To do");
    ok(&["after", &todo, "vm-yew:ela/3"]);
    patch(&done, |t| { t.put("stage", "done"); }).unwrap();
    ok(&["archive", &put_away]);
    ok(&["choix", "corriger", &id, "1", WORDS]);
    says(&far, &[as_ela(&corrected(&w, &id))]);
    let was = [&done, &put_away, &other].map(|x| task(x));
    far_pass(); far_pass();
    assert_eq!(told(&w, &at_work).iter().filter(|p| p.contains(WORDS)).count(), 1);
    for x in [&waits, &todo] { assert_eq!(queued(x).matches(WORDS).count(), 1, "{x}"); }
    assert!(queued(&waits).contains("vm-yew"));
    assert_eq!((task(&waits).s("stage"), task(&todo).s("stage")), ("after", "todo"));
    assert_eq!([&done, &put_away, &other].map(|x| task(x)), was);
}

#[test]
fn a_machine_that_does_not_answer_is_asked_again_and_a_task_linked_after_a_correction_is_not_told_of_it() {
    let (w, far) = far_world();
    let (id, _) = chose(&w);
    says(&far, &[as_ela(&corrected(&w, &id))]);
    let early = w.add("Early");
    ok(&["after", &early, "vm-yew:ela/3"]);
    ok(&["choix", "corriger", &id, "1", WORDS]);
    far.ends("vm-yew", "after", "", "ssh: timed out\n", 255);
    far_pass();
    assert_eq!(queued(&early), "");
    // Linked once it was corrected: nothing to take back. The early one is told all the same.
    says(&far, &[as_ela(&corrected(&w, &id))]);
    let (late, added) = (w.add("Late"), "proj/4");
    ok(&["delegate", &late, "--after", "vm-yew:ela/3"]);
    ok(&["add", "Added late", "--after", "vm-yew:ela/3"]);
    far_pass();
    assert_eq!((queued(&early).matches(WORDS).count(), queued(&late).as_str(), queued(added).as_str()), (1, "", ""));
}

#[test]
fn a_correction_is_told_with_the_choice_it_was_given_to_also_once_that_was_reported_again() {
    let (w, _far) = far_world();
    let (id, sha) = chose(&w);
    ok(&["choix", "corriger", &id, "1", WORDS]);
    common::pilot::in_pane(&w, &task(&id).at("link").t("pane"));
    let tree = std::path::PathBuf::from(task(&id).s("worktree"));
    std::fs::write(tree.join("ex4.md"), "other\n").unwrap();
    git(&tree, &["commit", "-qa", "--amend", "--no-edit"]);
    let new = git(&tree, &["rev-parse", "HEAD"]);
    ok(&["report", &id, "--choix", "--question", "Autre question ?", "--option", "cards", "--pourquoi", "Reason for cards", "--preuve", "p", "--commit", &new]);
    let a = corrected(&w, &id);
    let text = a.arr("corrections")[0].s("text");
    for x in [EX4, "Option taken: oui", "EX4 contredit la règle 3", sha.as_str()] { assert!(text.contains(x), "{x}: {text}"); }
    assert!(!text.contains("cards") && !text.contains(&new) && a.arr("corrections").len() == 1, "{text}");
    common::pilot::in_pane(&w, "");
}

#[test]
fn the_keeper_asks_for_a_task_at_work_too() {
    let (w, far) = far_world();
    let (id, _) = chose(&w);
    let a = working(&w, "At work");
    after(&a, "vm-yew:ela/3");
    ok(&["choix", "corriger", &id, "1", WORDS]);
    says(&far, &[as_ela(&corrected(&w, &id))]);
    sw::clock::advance(60_000);
    sw::keeper::tick_once(&w.socket, false);
    common::pilot::drain();
    assert!(told(&w, &a).iter().any(|p| p.contains(WORDS)), "{:?}", told(&w, &a));
}
