//! What a file of the QA's matrix cites (docs/qa.md): only a row of the matrix, by its id or its words, is a citation;
//! the repo's own ids (a decision `D-…`, a spec's `E26`) make no verdict invalid, and a file with no row cited is a gap.
use super::{itself, started, until, work};
use crate::common::*;
use serde_json::{json, Value};
use sw::json::*;
use sw::qa::{gaps, read};

const HEAD: &str = "abcdef1234567";
const REAL: [(&str, &str); 2] = [("docs/rules/DECISIONS.md", "D-2026-11-25-ln10"), ("skills/nouveau-ticket/SKILL.md", "E26")];
fn of(path: &str, cites: &[&str]) -> sw::err::Res<Option<Obj>> {
    let v = json!({ "commit": HEAD,
        "elements": [{ "element": "CS1 x", "proof": "p", "status": "conforme" }, { "element": "Critère 2", "proof": "p", "status": "conforme" }],
        "files": cites.iter().map(|c| json!({ "path": path, "element": c })).collect::<Vec<Value>>() });
    read(&v.to_string(), HEAD, &[path.to_string()], &["CS1".to_string()])
}
fn off(path: &str) -> Vec<String> { vec![format!("{path} : hors plan, aucun élément du plan ne justifie ce fichier")] }

#[test]
fn a_file_that_cites_an_id_of_the_repo_has_a_verdict_with_a_gap_not_no_verdict() {
    // TCK-2126 and WRK-76, 26/11: « docs/rules/DECISIONS.md cites D-2026-11-25-ln10, which is no row of the matrix »,
    // « skills/nouveau-ticket/SKILL.md cites E26 »: the whole verdict was void, and the QA asked again fell on it again.
    for (path, other) in REAL {
        assert_eq!(gaps(&of(path, &[other]).unwrap_or_else(|e| panic!("{other}: {e}")).unwrap()), off(path), "{other}: a gap, never conform by default");
        // beside a row it is no citation, and the row justifies the file
        for cites in [&["CS1", other][..], &[&format!("CS1, {other}")], &[&format!("{other}, Critère 2")]] {
            let v = of(path, cites).unwrap_or_else(|e| panic!("{cites:?}: {e}")).unwrap();
            assert!(gaps(&v).is_empty(), "{cites:?}: {:?}", gaps(&v));
        }
    }
}

#[test]
fn only_a_rows_exact_id_or_words_justify_a_file() {
    for cites in ["CS999", "CS12", "autre chose", "Critère", "pas CS1", "CS1 (D-2026-11-25-ln10)"] { assert_eq!(gaps(&of("f.txt", &[cites]).unwrap().unwrap()), off("f.txt"), "{cites}"); }
    for cites in ["CS1", "CS1 x", "Critère 2", "CS1, CS999", " CS1 ,Critère 2"] { assert!(gaps(&of("f.txt", &[cites]).unwrap().unwrap()).is_empty(), "{cites}"); }
}

#[test]
fn on_a_task_the_file_that_cites_a_decision_id_is_a_gap_off_the_plan_kept_for_information() {
    let w = itself(json!({}));
    w.script(json!({ "worker": [work(1)], "qa": [{ "qa": { "files": [{ "path": "f.txt", "element": "D-2026-11-25-ln10" }] } }] }));
    let id = w.add("TCK-2126");
    delegate(&id);
    let t = until(&id, "done");
    assert_eq!(strings(t.at("qa").at("gaps")), off("f.txt"), "{}", t.at("qa"));
    assert_eq!(started(&w), ["author", "r", "q"], "a verdict the first time, and nothing went back");
}

#[test]
fn an_explicit_off_the_plan_stays_a_gap_in_either_order() {
    for cites in ["hors plan, CS1", "CS1, hors plan", "CS1, Hors plan : utile mais non prévu"] { assert_eq!(gaps(&of("f.txt", &[cites]).unwrap().unwrap()), off("f.txt"), "{cites}"); }
    assert_eq!(gaps(&of("f.txt", &["CS1", "hors plan"]).unwrap().unwrap()), off("f.txt"), "in two entries");
}

#[test]
fn a_rows_exact_words_with_a_comma_still_justify_the_file_beside_another_id() {
    let row = "Créer le ticket, puis vérifier sa décision";
    let of = |cites: &str| {
        let v = json!({ "commit": HEAD, "elements": [{ "element": row, "proof": "p", "status": "conforme" }], "files": [{ "path": "skills/nouveau-ticket/SKILL.md", "element": cites }] });
        gaps(&read(&v.to_string(), HEAD, &["skills/nouveau-ticket/SKILL.md".to_string()], &[]).unwrap().unwrap())
    };
    for cites in [row.to_string(), format!("E26, {row}"), format!("{row}, E26"), format!("E26,{row} , D-2026-11-25-ln10")] { assert!(of(&cites).is_empty(), "{cites}: {:?}", of(&cites)); }
    for cites in ["Créer le ticket", "puis vérifier sa décision", "E26, Créer le ticket"] { assert_eq!(of(cites), off("skills/nouveau-ticket/SKILL.md"), "{cites}"); }
}
