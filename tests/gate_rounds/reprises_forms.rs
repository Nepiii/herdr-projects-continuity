//! The forms of a family the agent is given from its second reprise: read from the whole history of reviews, each
//! one JSON object of its id, the kind of its proof, its whole subject and its whole proof as written, so that two
//! forms never read the same.
use super::reprises::{back, forms_in};
use super::{finding, pane_prompts, settled, verdict, work};
use crate::common;
use common::*;
use serde_json::{json, Value};
use sw::actions::finish_line as fl;
use sw::gate as g;
use sw::json::*;

fn world_of(settings: Value) -> World { world_with(Opts { repo: true, origin: true, settings, ..Default::default() }) }
fn last_prompt(w: &World, id: &str) -> String { pane_prompts(w, &task(id)).last().cloned().unwrap_or_default() }
/// A review of one finding: `F1` again when `rep`, with this subject and this proof.
fn one(rep: bool, subject: &str, proof: Value) -> Value {
    let mut v = back(if rep { "F1" } else { "" }, subject);
    v["verdict"]["findings"][0]["proof"] = proof;
    if rep { v["verdict"]["findings"][0]["id"] = json!("F1"); }
    v
}
/// Two reviews of F1, then a third at the family's second reprise, sent by hand: the forms it gives.
fn forms_of(first: (&str, Value), second: (&str, Value)) -> Vec<Value> {
    let w = world_of(json!({ "review.rounds": 0 }));
    w.script(json!({ "worker": (1..=4).map(work).collect::<Vec<_>>(), "reviewer": [one(false, first.0, first.1), one(true, second.0, second.1), one(true, "again", json!("ran it again"))] }));
    let id = w.add("Two forms");
    delegate(&id);
    for _ in 0..2 { settled(&id, "approval"); fl::send_review(&id).unwrap(); }
    settled(&id, "approval");
    fl::send_review(&id).unwrap();
    let p = last_prompt(&w, &id);
    assert!(p.contains(g::STRUCTURE), "{p}");
    forms_in(&p)
}
fn proofs(forms: &[Value]) -> Vec<Value> { forms.iter().map(|f| f.at("proof").clone()).collect() }

#[test]
fn reviews_saved_before_the_forms_existed_give_every_form_of_their_history() {
    let w = world_of(json!({ "review.rounds": 0 }));
    w.script(json!({ "worker": (1..=4).map(work).collect::<Vec<_>>(), "reviewer": [back("", "first form"), back("F1", "second form"), back("F2", "third form")] }));
    let id = w.add("Saved before");
    delegate(&id);
    for _ in 0..2 { settled(&id, "approval"); fl::send_review(&id).unwrap(); }
    settled(&id, "approval");
    // as an older version saved them: no forms anywhere, no whole proof kept
    let strip = |v: &mut Value| { for f in v["findings"].as_array_mut().into_iter().flatten() { if let Some(o) = f.as_object_mut() { o.remove("formes"); o.remove("written"); o.remove("sent"); } } };
    sw::store::tasks::patch(&id, |t| { let mut rv = t.at("review").clone(); strip(&mut rv); t.put("review", rv); let mut h = t.arr("reviews").to_vec(); h.iter_mut().for_each(strip); t.put("reviews", h); }).unwrap();
    fl::send_review(&id).unwrap();
    let forms = forms_in(&last_prompt(&w, &id));
    assert_eq!(forms, vec![json!({ "id": "F1", "kind": "text", "proof": "ran it → it is wrong", "ran": null, "saw": null, "subject": "first form" }), json!({ "id": "F2", "kind": "text", "proof": "ran it → it is wrong", "ran": null, "saw": null, "subject": "second form" })]);
}

#[test]
fn each_form_is_given_whole_its_subject_and_its_proof_however_long() {
    let long = "a store code hidden by formatting around the department in a fax order ".repeat(9);
    let forms = forms_of((&format!("{long}as a Markdown link"), json!(format!("{long}MARKDOWN-LINK"))), (&format!("{long}as an HTML tag"), json!(format!("{long}HTML-TAG"))));
    assert_eq!(forms.len(), 2);
    assert_eq!((forms[0].t("subject"), forms[1].t("subject")), (format!("{long}as a Markdown link").trim().to_string(), format!("{long}as an HTML tag").trim().to_string()));
    assert_eq!(proofs(&forms), vec![json!(format!("{long}MARKDOWN-LINK")), json!(format!("{long}HTML-TAG"))]);
}

#[test]
fn the_same_id_and_subject_with_another_proof_is_another_form() {
    let forms = forms_of(("the store code is lost", json!("as a Markdown link")), ("the store code is lost", json!("as an HTML tag")));
    assert_eq!(proofs(&forms), vec![json!("as a Markdown link"), json!("as an HTML tag")]);
}

#[test]
fn proofs_told_apart_only_by_spaces_lines_or_a_written_return_sign_are_two_forms() {
    for (a, b) in [("Heading\nStore code", "Heading Store code"), ("<h2>Code\nmagasin</h2>", "<h2>Code⏎magasin</h2>")] {
        let start = "ran the parser on a fax whose department is written around the store code, ".repeat(9);
        let forms = forms_of(("the heading is read", json!(format!("{start}{a}"))), ("the heading is read", json!(format!("{start}{b}"))));
        assert_eq!(proofs(&forms), vec![json!(format!("{start}{a}")), json!(format!("{start}{b}"))]);
    }
}

#[test]
fn a_proof_keeps_its_kind_a_text_that_copies_a_value_and_that_value_are_two_forms() {
    let fields = json!({ "ran": "parse fixture.html", "saw": "MARKDOWN-LINK" });
    for (text, value) in [(fields.to_string(), fields.clone()), ("false".into(), json!(false)), ("0".into(), json!(0))] {
        let forms = forms_of(("the store code is lost", json!(text)), ("the store code is lost", value.clone()));
        assert_eq!(proofs(&forms), vec![json!(text), value.clone()], "{forms:?}");
        assert_eq!(forms[0].t("kind"), "text");
        assert_ne!(forms[1].t("kind"), "text");
    }
}

#[test]
fn proofs_in_fields_whose_words_joined_read_the_same_are_two_forms() {
    let (a, b) = (json!({ "ran": "compare before\nafter", "saw": "old → new" }), json!({ "ran": "compare before\nafter → old", "saw": "new" }));
    let forms = forms_of(("the diff is wrong", a.clone()), ("the diff is wrong", b.clone()));
    assert_eq!(proofs(&forms), vec![a, b]);
}

#[test]
fn no_proof_and_an_empty_proof_are_two_forms() {
    // as the board reads what the reviewer wrote: proof left out, then written empty
    let review = |raw: Value, h: &[Value]| { let f = g::read_findings(&json!([raw])); let mut rv = obj(json!({ "meets": false, "text": "Looked.", "findings": f })); g::stamp(&mut rv, "major"); g::count_reprises(&mut rv, h); Value::Object(rv) };
    let mut h = vec![];
    for raw in [json!({ "id": "F1", "severity": "critical", "subject": "s" }), json!({ "id": "F1", "severity": "critical", "subject": "s", "proof": "", "repete": "F1" }), json!({ "id": "F1", "severity": "critical", "subject": "s", "proof": "ran it again", "repete": "F1" })] { let rv = review(raw, &h); h.push(rv); }
    assert_eq!(h[2].arr("findings")[0].i("reprises"), 2, "{}", h[2]);
    let forms = forms_in(&g::review_message(&g::with_forms(&h[2], &h), false));
    assert_eq!(proofs(&forms), vec![Value::Null, json!("")], "{forms:?}");
}

#[test]
fn proofs_in_ran_and_saw_beside_an_empty_proof_stay_two_forms() {
    let fields = |saw: &str| json!({ "proof": "", "ran": "parse fax", "saw": saw });
    let mut forms = vec![];
    let w = world_of(json!({ "review.rounds": 0 }));
    let with = |saw: &str, rep: bool| { let mut v = back(if rep { "F1" } else { "" }, "the store code is lost"); let f = &mut v["verdict"]["findings"][0]; f["proof"] = json!(""); f["ran"] = json!("parse fax"); f["saw"] = json!(saw); if rep { f["id"] = json!("F1"); } v };
    w.script(json!({ "worker": (1..=4).map(work).collect::<Vec<_>>(), "reviewer": [with("Markdown link", false), with("HTML tag", true), with("again", true)] }));
    let id = w.add("Legacy fields");
    delegate(&id);
    for _ in 0..2 { settled(&id, "approval"); fl::send_review(&id).unwrap(); }
    settled(&id, "approval");
    fl::send_review(&id).unwrap();
    forms.extend(forms_in(&last_prompt(&w, &id)));
    let got: Vec<(Value, Value, Value)> = forms.iter().map(|f| (f.at("proof").clone(), f.at("ran").clone(), f.at("saw").clone())).collect();
    assert_eq!(got, vec![(json!(""), json!("parse fax"), json!("Markdown link")), (json!(""), json!("parse fax"), json!("HTML tag"))], "{forms:?}");
}

#[test]
fn a_note_for_the_human_never_enters_the_forms() {
    let review = |raw: Vec<Value>, h: &[Value]| { let f = g::read_findings(&json!(raw)); let mut rv = obj(json!({ "meets": false, "text": "Looked.", "findings": f })); g::stamp(&mut rv, "major"); g::count_reprises(&mut rv, h); Value::Object(rv) };
    let f1 = |proof: &str, rep: bool| { let mut f = json!({ "id": "F1", "severity": "critical", "subject": "the store code is lost", "proof": proof }); if rep { f["repete"] = json!("F1"); } f };
    let note = json!({ "id": "F1", "severity": "critical", "subject": "SECRET-NOTE subject", "proof": "SECRET-NOTE proof", "preexisting": true });
    let mut h = vec![];
    for raw in [vec![f1("first", false)], vec![f1("second", true), note], vec![f1("third", true)]] { let rv = review(raw, &h); h.push(rv); }
    let msg = g::review_message(&g::with_forms(&h[2], &h), false);
    assert!(msg.contains(g::STRUCTURE), "{msg}");
    assert_eq!(proofs(&forms_in(&msg)), vec![json!("first"), json!("second")], "{msg}");
    assert!(!msg.contains("SECRET-NOTE"), "{msg}");
}

#[test]
fn a_form_sent_back_by_hand_below_the_gate_stays_in_the_list() {
    let w = world_of(json!({ "review.rounds": 0, "review.mustFix": "major" }));
    let minor = |subject: &str, rep: &str| verdict(vec![finding("minor", subject, if rep.is_empty() { json!({}) } else { json!({ "repete": rep }) })], json!({}));
    w.script(json!({ "worker": (1..=4).map(work).collect::<Vec<_>>(), "reviewer": [minor("as a Markdown link", ""), back("F1", "as an HTML tag"), back("F2", "in bold")] }));
    let id = w.add("By hand, minor");
    delegate(&id);
    for _ in 0..2 { settled(&id, "approval"); fl::send_review(&id).unwrap(); }
    assert!(pane_prompts(&w, &task(&id))[1].contains("Required: fix each of these.\n- [minor] as a Markdown link"), "{:?}", pane_prompts(&w, &task(&id)));
    settled(&id, "approval");
    fl::send_review(&id).unwrap();
    let subjects: Vec<String> = forms_in(&last_prompt(&w, &id)).iter().map(|f| f.t("subject")).collect();
    assert_eq!(subjects, ["as a Markdown link", "as an HTML tag"]);
}

#[test]
fn a_form_whose_review_never_went_back_is_not_in_the_list() {
    let w = world_of(json!({ "review.rounds": 0, "review.mustFix": "major" }));
    let minor = |subject: &str, rep: &str| verdict(vec![finding("minor", subject, if rep.is_empty() { json!({}) } else { json!({ "repete": rep }) })], json!({}));
    w.script(json!({ "worker": (1..=4).map(work).collect::<Vec<_>>(), "reviewer": [minor("as a Markdown link", ""), back("F1", "as an HTML tag"), back("F2", "in bold")] }));
    let id = w.add("Not sent");
    delegate(&id);
    // the first review is never sent back: another request starts the work again
    settled(&id, "approval");
    sw::actions::talk::tell(&id, "Also handle the bold case.", false).unwrap();
    settled(&id, "approval");
    fl::send_review(&id).unwrap();
    assert!(pane_prompts(&w, &task(&id)).iter().all(|p| !p.contains("as a Markdown link")));
    settled(&id, "approval");
    fl::send_review(&id).unwrap();
    let subjects: Vec<String> = forms_in(&last_prompt(&w, &id)).iter().map(|f| f.t("subject")).collect();
    assert_eq!(subjects, ["as an HTML tag"]);
}
