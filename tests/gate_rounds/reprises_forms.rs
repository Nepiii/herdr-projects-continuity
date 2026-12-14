//! The forms of a family the agent is given from its second reprise: read from the whole history of reviews, each
//! subject whole, each told apart by its whole subject and proof and shown where it differs.
use super::reprises::back;
use super::{pane_prompts, settled, work};
use crate::common;
use common::*;
use serde_json::{json, Value};
use sw::actions::finish_line as fl;
use sw::gate as g;
use sw::json::*;

fn reviews(rest: Vec<Value>) -> Vec<Value> { [vec![back("", "first form"), back("F1", "second form"), back("F2", "third form")], rest].concat() }
fn world_of(settings: Value) -> World { world_with(Opts { repo: true, origin: true, settings, ..Default::default() }) }
fn last_prompt(w: &World, id: &str) -> String { pane_prompts(w, &task(id)).last().cloned().unwrap_or_default() }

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
    settled(&id, "approval");
    fl::send_review(&id).unwrap();
    let p = last_prompt(&w, &id);
    let forms: Vec<&str> = p.lines().filter(|l| l.starts_with("  - F1: ")).collect();
    assert_eq!(forms.len(), 3, "{p}");
    assert!(forms[0] != forms[1] && forms[1] != forms[2] && forms[0] != forms[2], "{forms:#?}");
    assert!(forms[1].contains("BOLD") && forms[2].contains("ENTITY") && forms[0].contains("MARKDOWN"), "{forms:#?}");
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

#[test]
fn forms_whose_lines_read_the_same_but_for_their_ids_each_show_what_tells_them_apart() {
    let w = world_of(json!({ "review.rounds": 9, "review.total": 20 }));
    let long = "a store code hidden by formatting around the department in a fax order ".repeat(6);
    w.script(json!({ "worker": (1..=4).map(work).collect::<Vec<_>>(), "reviewer": [back("", &format!("{long}as a Markdown link")), back("F1", &format!("{long}as an HTML tag")), back("F2", "third form"), back("", "")] }));
    let id = w.add("Other ids");
    delegate(&id);
    let t = settled(&id, "approval");
    let p = &pane_prompts(&w, &t)[3];
    let forms: Vec<&str> = p.lines().filter(|l| l.starts_with("  - F1: ") || l.starts_with("  - F2: ")).collect();
    assert_eq!(forms.len(), 2, "{p}");
    assert!(forms[0].contains("as a Markdown link") && forms[1].contains("as an HTML tag"), "{forms:#?}");
}

#[test]
fn a_line_break_and_a_space_in_a_proof_are_two_forms_and_show_where_escaped() {
    let w = world_of(json!({ "review.rounds": 0 }));
    let same = |proof: &str, rep: bool| { let mut v = back(if rep { "F1" } else { "" }, "the heading is read as the store code"); v["verdict"]["findings"][0]["proof"] = json!(proof); if rep { v["verdict"]["findings"][0]["id"] = json!("F1"); } v };
    w.script(json!({ "worker": (1..=4).map(work).collect::<Vec<_>>(), "reviewer": [same("parsed \"Heading\nStore code\"", false), same("parsed \"Heading Store code\"", true), same("parsed it again", true)] }));
    let id = w.add("Spaces");
    delegate(&id);
    for _ in 0..2 { settled(&id, "approval"); fl::send_review(&id).unwrap(); }
    settled(&id, "approval");
    fl::send_review(&id).unwrap();
    let p = last_prompt(&w, &id);
    let forms: Vec<&str> = p.lines().filter(|l| l.starts_with("  - F1: ")).collect();
    assert_eq!(forms.len(), 2, "{p}");
    assert!(forms[0].contains("Heading\\nStore") && forms[1].contains("Heading Store") && !forms[1].contains("\\n"), "{forms:#?}");
}

#[test]
fn long_subjects_with_other_proofs_keep_their_ends() {
    // other ids, other short proofs: each subject's end is still shown
    let w = world_of(json!({ "review.rounds": 9, "review.total": 20 }));
    let long = "a store code hidden by formatting around the department in a fax order ".repeat(6);
    let with = |rep: &str, subject: &str, proof: &str| { let mut v = back(rep, subject); v["verdict"]["findings"][0]["proof"] = json!(proof); v };
    w.script(json!({ "worker": (1..=4).map(work).collect::<Vec<_>>(), "reviewer": [with("", &format!("{long}as a Markdown link"), "fixture-1"), with("F1", &format!("{long}as an HTML tag"), "fixture-2"), back("F2", "third form"), back("", "")] }));
    let id = w.add("Long subjects, other proofs");
    delegate(&id);
    let t = settled(&id, "approval");
    let p = &pane_prompts(&w, &t)[3];
    assert!(p.contains("as a Markdown link (proof: fixture-1)") && p.contains("as an HTML tag (proof: fixture-2)"), "{p}");
}

#[test]
fn proofs_in_fields_whose_words_joined_read_the_same_stay_two_forms() {
    let w = world_of(json!({ "review.rounds": 0 }));
    let fields = |ran: &str, saw: &str, rep: bool| { let mut v = back(if rep { "F1" } else { "" }, "the diff is wrong"); v["verdict"]["findings"][0]["proof"] = json!({ "ran": ran, "saw": saw }); if rep { v["verdict"]["findings"][0]["id"] = json!("F1"); } v };
    w.script(json!({ "worker": (1..=4).map(work).collect::<Vec<_>>(), "reviewer": [fields("compare before\nafter", "old → new", false), fields("compare before\nafter → old", "new", true), fields("compare again", "same", true)] }));
    let id = w.add("Fields");
    delegate(&id);
    for _ in 0..2 { settled(&id, "approval"); fl::send_review(&id).unwrap(); }
    settled(&id, "approval");
    fl::send_review(&id).unwrap();
    let p = last_prompt(&w, &id);
    let forms: Vec<&str> = p.lines().filter(|l| l.starts_with("  - F1: ")).collect();
    assert_eq!(forms.len(), 2, "{p}");
    assert_ne!(forms[0], forms[1], "{forms:#?}");
}

/// Two forms of F1 with these proofs, then a third review at the family's second reprise sent by hand: its forms.
fn forms_of(first: Value, second: Value) -> Vec<String> {
    let w = world_of(json!({ "review.rounds": 0 }));
    let with = |proof: &Value, rep: bool| { let mut v = back(if rep { "F1" } else { "" }, "the store code is lost"); v["verdict"]["findings"][0]["proof"] = proof.clone(); if rep { v["verdict"]["findings"][0]["id"] = json!("F1"); } v };
    w.script(json!({ "worker": (1..=4).map(work).collect::<Vec<_>>(), "reviewer": [with(&first, false), with(&second, true), with(&json!("parsed it again"), true)] }));
    let id = w.add("Two proofs");
    delegate(&id);
    for _ in 0..2 { settled(&id, "approval"); fl::send_review(&id).unwrap(); }
    settled(&id, "approval");
    fl::send_review(&id).unwrap();
    last_prompt(&w, &id).lines().filter(|l| l.starts_with("  - F1: ")).map(str::to_string).collect()
}

#[test]
fn a_text_that_copies_a_proofs_json_and_that_proof_in_fields_are_two_forms() {
    let fields = json!({ "ran": "parse fixture.html", "saw": "MARKDOWN-LINK" });
    let forms = forms_of(json!(fields.to_string()), fields);
    assert_eq!(forms.len(), 2, "{forms:#?}");
    assert_ne!(forms[0], forms[1], "{forms:#?}");
}

#[test]
fn a_line_break_and_a_written_return_sign_in_long_proofs_never_show_the_same() {
    let start = "ran the parser on a fax whose department is written around the store code, ".repeat(9);
    let forms = forms_of(json!(format!("{start}<h2>Code\nmagasin</h2>")), json!(format!("{start}<h2>Code⏎magasin</h2>")));
    assert_eq!(forms.len(), 2, "{forms:#?}");
    assert_ne!(forms[0], forms[1], "{forms:#?}");
    assert!(forms[0].contains("Code\\nmagasin") && forms[1].contains("Code\\u23cemagasin"), "{forms:#?}");
}
