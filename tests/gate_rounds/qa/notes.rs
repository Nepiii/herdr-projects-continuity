//! The fidelity QA counts a gap only for a criterion (docs/qa.md): a gap of documentation, wording or method is a note,
//! kept in the verdict, on the task and on the pull request.
use super::*;
use crate::common;
use common::*;
use serde_json::json;
use sw::json::*;
use sw::qa::{self, gaps};

const HEAD: &str = "abcdef1234567";
fn of(status: &str, notes: Value) -> Obj {
    let v = json!({ "commit": HEAD, "elements": [{ "element": "CS1 x", "proof": "le test passe", "status": status }], "files": [{ "path": "f.txt", "element": "CS1" }], "notes": notes });
    qa::read(&v.to_string(), HEAD, &["f.txt".to_string()], &["CS1".to_string()]).unwrap().unwrap()
}

#[test]
fn a_gap_of_documentation_alone_is_conform_and_a_failed_criterion_is_not() {
    // ART-122, 26/11: « écart documentaire minor, sans critère fonctionnel échoué » refused the approve
    let doc = json!(["le plan dit que les preuves sont prises sur le dernier commit ; elles l'étaient sur celui d'avant la fusion de main"]);
    let v = of("conforme", doc.clone());
    assert!(gaps(&v).is_empty(), "{:?}", gaps(&v));
    assert_eq!(v.at("notes"), &doc, "the note is kept in the verdict");
    assert_eq!(gaps(&of("différent", doc)), ["CS1 x : différent. Constat : le test passe"]);
    assert_eq!(gaps(&of("manquant", json!([]))).len(), 1);
    assert!(of("conforme", Value::Null).arr("notes").is_empty(), "no notes: none");
}

#[test]
fn on_a_task_a_note_merges_and_is_said_on_the_task_and_on_the_pull_request() {
    let w = world_with(Opts { repo: true, origin: true, settings: json!({ "merge.by": "itself" }), ..Default::default() });
    w.gh_says(json!({ "origin": w.base.join("origin.git").display().to_string() }));
    w.script(json!({ "worker": [work(1)], "qa": [{ "qa": { "notes": ["preuve prise avant la fusion de main"] } }] }));
    let id = w.add("Note");
    delegate(&id);
    let t = until(&id, "done");
    assert_eq!((t.at("qa").at("conform"), t.at("qa").at("notes")), (&json!(true), &json!(["preuve prise avant la fusion de main"])));
    let log = gh_log(&w);
    assert!(log.contains("**QA de fidélité · conforme**") && log.contains("Remarques, sans effet sur le verdict :\n- preuve prise avant la fusion de main"), "{log}");
}

#[test]
fn the_approval_message_says_the_verdict_of_its_own_head_only() {
    use sw::finish::qa::said;
    let t = obj(json!({ "qa": { "head": HEAD, "conform": false, "gaps": ["x"] } }));
    assert_eq!(said(&t, HEAD), "Fidelity QA: 1 gap(s), for information.");
    assert_eq!(said(&t, "0000000"), "", "another head's verdict says nothing");
    assert_eq!(said(&obj(json!({ "qa": { "head": HEAD, "conform": true, "gaps": [] } })), HEAD), "");
    assert!(said(&obj(json!({ "qa": { "head": HEAD, "error": "no file" } })), HEAD).contains("no verdict (no file)"));
}
