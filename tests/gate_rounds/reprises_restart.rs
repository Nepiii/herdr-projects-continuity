//! A task stopped because a family of faults came back a third time: it stops at the review limit in every mode and
//! starts again as from it, a token budget reached never closes it, and the forms the agent is given are read from the
//! whole history of reviews, each subject whole, each told apart by its whole proof and shown where it differs.
use super::reprises::{back, motif};
use super::{pane_prompts, settled, work};
use crate::common;
use common::*;
use serde_json::{json, Value};
use sw::actions::finish_line as fl;
use sw::gate as g;
use sw::json::*;
use sw::store::tasks::{update, Change};

fn reviews(rest: Vec<Value>) -> Vec<Value> { [vec![back("", "first form"), back("F1", "second form"), back("F2", "third form")], rest].concat() }
fn world_of(settings: Value) -> World { world_with(Opts { repo: true, origin: true, settings, ..Default::default() }) }
fn last_prompt(w: &World, id: &str) -> String { pane_prompts(w, &task(id)).last().cloned().unwrap_or_default() }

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
    // the same stop as at the review limit, restarted the same way, with a reduced scope or a question as its note
    w.script(json!({ "worker": [work(6)], "reviewer": [back("", "unrelated")] }));
    fl::send_error_noted(&id, "Reduced scope: the first form only.").unwrap();
    assert!(last_prompt(&w, &id).contains(g::STRUCTURE), "{}", last_prompt(&w, &id));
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
    assert!(p.contains(g::STRUCTURE) && p.contains("Forms already seen:\n  - F1: first form (proof: ran it → it is wrong)\n  - F2: second form (proof: ran it → it is wrong)"), "{p}");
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
    assert!(p[3].contains(&format!("  - F1: {long}as a Markdown link (proof:")) && p[3].contains("as an HTML tag (proof:"), "{}", p[3]);
}

#[test]
fn a_form_is_each_review_of_it_the_same_id_and_subject_with_another_proof_included() {
    let w = world_of(json!({ "review.rounds": 0 }));
    let same = |proof: &str, rep: bool| { let mut v = back(if rep { "F1" } else { "" }, "the store code is lost"); v["verdict"]["findings"][0]["proof"] = json!(proof); if rep { v["verdict"]["findings"][0]["id"] = json!("F1"); } v };
    w.script(json!({ "worker": (1..=4).map(work).collect::<Vec<_>>(), "reviewer": [same("as a Markdown link", false), same("as an HTML tag", true), same("in bold", true)] }));
    let id = w.add("Same id");
    delegate(&id);
    for _ in 0..2 { settled(&id, "approval"); fl::send_review(&id).unwrap(); }
    let t = settled(&id, "approval");
    assert_eq!(t.at("review").arr("findings")[0].i("reprises"), 2, "{}", t.at("review"));
    // as an older version saved them, then sent again
    let strip = |v: &mut Value| { for f in v["findings"].as_array_mut().into_iter().flatten() { if let Some(o) = f.as_object_mut() { o.remove("formes"); } } };
    sw::store::tasks::patch(&id, |t| { let mut rv = t.at("review").clone(); strip(&mut rv); t.put("review", rv); let mut h = t.arr("reviews").to_vec(); h.iter_mut().for_each(strip); t.put("reviews", h); }).unwrap();
    fl::send_review(&id).unwrap();
    let p = last_prompt(&w, &id);
    assert!(p.contains("Forms already seen:\n  - F1: the store code is lost (proof: as a Markdown link)\n  - F1: the store code is lost (proof: as an HTML tag)\n"), "{p}");
}

/// Every way to start or wake the agent, with no note: none goes through while the family's stop is held, whoever
/// asks, after any other stop has written over the task's motif too; the restart with its note alone does.
#[test]
fn two_forms_whose_proofs_differ_only_past_the_cut_stay_two() {
    let w = world_of(json!({ "review.rounds": 0 }));
    let start = "ran the parser on a FAX whose department is written around the store code, and saw ".repeat(10);
    let same = |end: &str, rep: bool| { let mut v = back(if rep { "F1" } else { "" }, "the store code is lost"); v["verdict"]["findings"][0]["proof"] = json!(format!("{start}{end}")); if rep { v["verdict"]["findings"][0]["id"] = json!("F1"); } v };
    w.script(json!({ "worker": (1..=4).map(work).collect::<Vec<_>>(), "reviewer": [same("MARKDOWN-LINK", false), same("HTML-TAG", true), same("BOLD", true)] }));
    let id = w.add("Long proofs");
    delegate(&id);
    for _ in 0..2 { settled(&id, "approval"); fl::send_review(&id).unwrap(); }
    settled(&id, "approval");
    fl::send_review(&id).unwrap();
    let p = last_prompt(&w, &id);
    let forms = p.split("Forms already seen:").nth(1).unwrap_or_default().split("\nChange the structure").next().unwrap_or_default().to_string();
    assert_eq!(forms.matches("\n  - F1: the store code is lost").count(), 2, "{p}");
    assert!(forms.contains("MARKDOWN-LINK") && forms.contains("HTML-TAG"), "what tells them apart is shown: {forms}");
}

#[test]
fn three_forms_alike_at_both_ends_each_show_what_tells_it_from_every_other() {
    let w = world_of(json!({ "review.rounds": 0, "review.total": 20 }));
    let (start, end) = ("ran the parser on a FAX whose department is written around the store code, ".repeat(10), " and the claim came out at 54 euros".repeat(12));
    let filler = " then the parser went on through the rest of the order lines".repeat(3);
    let same = |mid: &str, rep: &str| { let mut v = back(rep, "the store code is lost"); v["verdict"]["findings"][0]["proof"] = json!(format!("{start}{mid}{end}")); if !rep.is_empty() { v["verdict"]["findings"][0]["id"] = json!("F1"); } v };
    let reviewer = [same("MARKDOWN", ""), same(&format!("HTML-TAG{filler}BOLD"), "F1"), same(&format!("HTML-TAG{filler}ENTITY"), "F1"), same("LIST", "F1")];
    w.script(json!({ "worker": (1..=5).map(work).collect::<Vec<_>>(), "reviewer": reviewer }));
    let id = w.add("Middle");
    delegate(&id);
    for _ in 0..3 { settled(&id, "approval"); fl::send_review(&id).unwrap(); }
    // the fourth review is the family's third reprise: the stop's reason gives the family and its three forms
    let t = settled(&id, "approval");
    assert_eq!(motif(&t).0, "limite-revue");
    assert!(motif(&t).1.contains("the fault of F1 came back 3 times") && motif(&t).1.contains("BOLD") && motif(&t).1.contains("ENTITY"), "{}", motif(&t).1);
    w.script(json!({ "worker": [work(6)], "reviewer": [back("", "unrelated")] }));
    fl::send_error_noted(&id, "Reduced scope: the markdown form only.").unwrap();
    let p = last_prompt(&w, &id);
    let forms: Vec<&str> = p.lines().filter(|l| l.starts_with("  - F1: ")).collect();
    assert_eq!(forms.len(), 3, "{p}");
    assert!(forms[0] != forms[1] && forms[1] != forms[2] && forms[0] != forms[2], "{forms:#?}");
    assert!(forms[1].contains("BOLD") && forms[2].contains("ENTITY") && forms[0].contains("MARKDOWN"), "{forms:#?}");
}

#[test]
fn every_command_that_lifts_a_familys_stop_refuses_it_without_a_note_even_after_a_poll_stops_it_again() {
    let w = world_of(json!({ "review.rounds": 9, "review.total": 20 }));
    w.script(json!({ "worker": (1..=5).map(work).collect::<Vec<_>>(), "reviewer": reviews(vec![back("F3", "fourth form")]) }));
    let id = w.add("A loop");
    delegate(&id);
    let before = settled(&id, "approval");
    let why = motif(&before).1;
    assert!(why.starts_with("the fault of F4"), "{why}");
    let sent = pane_prompts(&w, &before).len();
    let refused = |who: &str| {
        let cmds: Vec<(&str, Box<dyn Fn() -> Result<sw::actions::shared::Said, sw::err::Error>>)> = vec![
            ("retry", Box::new(|| fl::retry(&id))), ("retry with blank note", Box::new(|| fl::send_error_noted(&id, " \t "))),
            ("review", Box::new(|| fl::send_review(&id))), ("fix", Box::new(|| fl::send_failure(&id))),
            ("tell", Box::new(|| sw::actions::talk::tell(&id, "  ", false))),
        ];
        for (name, cmd) in cmds { let e = cmd().err().unwrap_or_else(|| panic!("{who}: {name} went through")); assert!(e.msg.contains("reduced scope or a question"), "{who}: {name}: {}", e.msg); }
        let t = task(&id);
        assert_eq!((t.s("stage"), motif(&t).0, pane_prompts(&w, &t).len()), ("approval", "limite-revue".to_string(), sent), "{who}");
    };
    refused("you");
    common::pilot::ok(&["set", "approve.coordinator", "yes"]);
    { let _co = sw::who_speaks::from_afar("coordinator"); refused("coordinator"); }
    // a failed check at the shared cap, read by a poll, stops it again (housekeeping/prs.rs): the family's reason stays
    update(&id, |t| { sw::finish::review_limit::mark(t, true); Ok(Change::Write) }).unwrap();
    assert_eq!(motif(&task(&id)).1, why);
    { let _co = sw::who_speaks::from_afar("coordinator"); refused("coordinator after a poll"); }
    // with a note: it goes
    w.script(json!({ "worker": [work(6)], "reviewer": [back("", "unrelated")] }));
    { let _co = sw::who_speaks::from_afar("coordinator"); fl::send_error_noted(&id, "Question first: which forms must the parser accept?").unwrap(); }
    assert!(last_prompt(&w, &id).ends_with("Question first: which forms must the parser accept?"));
}

#[test]
fn two_forms_whose_subjects_differ_only_past_the_saved_cut_stay_two_each_showing_its_end() {
    let w = world_of(json!({ "review.rounds": 0 }));
    let start = "the parser loses the store code when the department is written around it in a fax ".repeat(5);
    let one = |end: &str, rep: bool| { let mut v = back(if rep { "F1" } else { "" }, &format!("{start}{end}")); if rep { v["verdict"]["findings"][0]["id"] = json!("F1"); } v };
    w.script(json!({ "worker": (1..=4).map(work).collect::<Vec<_>>(), "reviewer": [one("MARKDOWN-LINK", false), one("HTML-TAG", true), one("BOLD", true)] }));
    let id = w.add("Long subjects");
    delegate(&id);
    for _ in 0..2 { settled(&id, "approval"); fl::send_review(&id).unwrap(); }
    settled(&id, "approval");
    fl::send_review(&id).unwrap();
    let p = last_prompt(&w, &id);
    let forms: Vec<&str> = p.lines().filter(|l| l.starts_with("  - F1: ")).collect();
    assert_eq!(forms.len(), 2, "{p}");
    assert!(forms[0].contains("MARKDOWN-LINK") && forms[1].contains("HTML-TAG"), "{forms:#?}");
}
