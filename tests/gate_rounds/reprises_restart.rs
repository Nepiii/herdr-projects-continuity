//! A task stopped because a family of faults came back a third time: it stops in every mode, a restart is taken only
//! with a reduced scope or a question (a coordinator's too), a token budget reached never closes it, and the forms
//! the agent is given are read from the whole history of reviews, each subject whole.
use super::reprises::{back, motif};
use super::{pane_prompts, settled, work};
use crate::common;
use common::*;
use serde_json::{json, Value};
use sw::actions::finish_line as fl;
use sw::gate as g;
use sw::json::*;

const SCOPE: &str = "reduced scope or a question";
fn reviews(rest: Vec<Value>) -> Vec<Value> { [vec![back("", "first form"), back("F1", "second form"), back("F2", "third form")], rest].concat() }
fn world_of(settings: Value) -> World { world_with(Opts { repo: true, origin: true, settings, ..Default::default() }) }
/// Four reviews of one family, the fourth at its third reprise: the task stops there.
fn stopped(w: &World) -> String {
    w.script(json!({ "worker": (1..=5).map(work).collect::<Vec<_>>(), "reviewer": reviews(vec![back("F3", "fourth form")]) }));
    let id = w.add("A loop");
    delegate(&id);
    let t = settled(&id, "approval");
    assert_eq!(motif(&t).0, "limite-revue", "{}", t.s("msg"));
    id
}
fn last_prompt(w: &World, id: &str) -> String { pane_prompts(w, &task(id)).last().cloned().unwrap_or_default() }

#[test]
fn a_restart_without_a_reduced_scope_or_a_question_is_refused_for_the_human_and_for_a_coordinator() {
    let w = world_of(json!({ "review.rounds": 9, "review.total": 20 }));
    let id = stopped(&w);
    let before = task(&id);
    for said in [fl::retry(&id), fl::send_review(&id), fl::send_error_noted(&id, "  ")] { assert!(said.unwrap_err().msg.contains(SCOPE)); }
    common::pilot::ok(&["set", "approve.coordinator", "yes"]);
    { let _co = sw::who_speaks::from_afar("coordinator"); for said in [fl::retry(&id), fl::send_review(&id), fl::send_error_noted(&id, "")] { assert!(said.unwrap_err().msg.contains(SCOPE)); } }
    assert_eq!(task(&id), before, "nothing changed");
    // with a reduced scope: sent, the scope after the findings and the change of structure
    w.script(json!({ "worker": [work(6)], "reviewer": [back("", "unrelated")] }));
    { let _co = sw::who_speaks::from_afar("coordinator"); fl::send_error_noted(&id, "Reduced scope: only the first form; the rest is a new task.").unwrap(); }
    let p = last_prompt(&w, &id);
    assert!(p.contains(g::STRUCTURE) && p.contains("Reduced scope: only the first form"), "{p}");
}

#[test]
fn with_review_rounds_0_a_family_back_a_third_time_stops_the_task_too() {
    let w = world_of(json!({ "review.rounds": 0 }));
    w.script(json!({ "worker": (1..=5).map(work).collect::<Vec<_>>(), "reviewer": reviews(vec![back("F3", "fourth form")]) }));
    let id = w.add("By hand");
    delegate(&id);
    for _ in 0..3 { settled(&id, "approval"); fl::send_review(&id).unwrap(); }
    let t = settled(&id, "approval");
    assert_eq!(motif(&t).0, "limite-revue", "{}", t.s("msg"));
    assert!(motif(&t).1.starts_with("the fault of F4 came back 3 times"), "{:?}", motif(&t));
    { let _co = sw::who_speaks::from_afar("coordinator"); assert!(fl::send_review(&id).unwrap_err().msg.contains("only the human")); }
    assert!(fl::send_review(&id).unwrap_err().msg.contains(SCOPE));
    assert_eq!(task(&id).s("stage"), "approval");
}

#[test]
fn a_report_whose_family_comes_back_a_third_time_right_at_its_token_limit_is_never_closed() {
    let w = world_of(json!({ "review.rounds": 9, "review.total": 20, "review.when": "always", "reviewer.agent": "claude" }));
    let ends = |v: Value| { let mut v = v; v["ends"] = json!("claude-review-1510-made"); v };
    let note = |n: i64| json!({ "note": format!("Reported {n}.") });
    w.script(json!({ "worker": (1..=5).map(note).collect::<Vec<_>>(), "reviewer": reviews(vec![back("F3", "fourth form")]).into_iter().map(ends).collect::<Vec<_>>() }));
    let id = w.add("A report");
    delegate_with(&id, json!({ "limit.tokens": "6040" }));
    let t = settled(&id, "approval");
    assert_ne!(t.s("stage"), "done", "{}", t.s("msg"));
    assert_eq!(t.at("review").at("pass"), &json!(false));
    for said in [fl::retry(&id), sw::actions::limits::carry_on(&id, false)] { let _ = said; }
    assert_ne!(task(&id).s("stage"), "done", "{}", task(&id).s("msg"));
}

#[test]
fn reviews_saved_before_the_forms_existed_give_every_form_of_their_history() {
    let w = world_of(json!({ "review.rounds": 0 }));
    w.script(json!({ "worker": (1..=4).map(work).collect::<Vec<_>>(), "reviewer": reviews(vec![]) }));
    let id = w.add("Saved before");
    delegate(&id);
    for _ in 0..2 { settled(&id, "approval"); fl::send_review(&id).unwrap(); }
    settled(&id, "approval");
    // as an older version saved them: no forms anywhere
    let strip = |v: &mut Value| { for f in v["findings"].as_array_mut().into_iter().flatten() { if let Some(o) = f.as_object_mut() { o.remove("formes"); } } };
    sw::store::tasks::patch(&id, |t| { let mut rv = t.at("review").clone(); strip(&mut rv); t.put("review", rv); let mut h = t.arr("reviews").to_vec(); h.iter_mut().for_each(strip); t.put("reviews", h); }).unwrap();
    fl::send_review(&id).unwrap();
    let p = last_prompt(&w, &id);
    assert!(p.contains(g::STRUCTURE) && p.contains("Forms already seen:\n  - F1: first form\n  - F2: second form"), "{p}");
}

#[test]
fn each_form_is_given_whole_however_long_its_common_start() {
    let w = world_of(json!({ "review.rounds": 9, "review.total": 20 }));
    let long = "a store code hidden by formatting around the department, ".repeat(5);
    w.script(json!({ "worker": (1..=4).map(work).collect::<Vec<_>>(), "reviewer": [back("", &format!("{long}as a Markdown link")), back("F1", &format!("{long}as an HTML tag")), back("F2", "third form"), back("", "")] }));
    let id = w.add("Long subjects");
    delegate(&id);
    let t = settled(&id, "approval");
    let p = pane_prompts(&w, &t);
    assert!(p[3].contains(&format!("  - F1: {}as a Markdown link", long.trim_end())) || p[3].contains(&format!("  - F1: {long}as a Markdown link")), "{}", p[3]);
    assert!(p[3].contains("as an HTML tag\n"), "{}", p[3]);
}
