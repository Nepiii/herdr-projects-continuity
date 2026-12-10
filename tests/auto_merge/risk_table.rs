//! The class of risk as a pure module (docs/risk.md): the table of what each input gives, with no file read.
use serde_json::{json, Value};
use sw::risk::{class, Input};

const AMOUNTS: &str = "### Liste avant/après des montants\n\n";
const THIRD: &str = "### Ce que reçoit un tiers\n\n";
const HEAD_T: &str = "| Flux | Champ | Valeur | Source |\n|---|---|---|---|\n";
const ALL: &str = "gw/\n@montants\n@tiers docs/T.md\n@verify /v\n@proposition changes/\n";
fn nothing() -> String { format!("{AMOUNTS}Aucun montant ne change.\n\n{THIRD}aucun envoi, brouillon, fichier ni écran pour un tiers\n") }
fn input() -> Input {
    Input { declared: Ok(Some(ALL.into())), declared_here: Ok(Some(ALL.into())), paths: Ok(vec!["f.txt".into()]), blobs: Value::Null, proposition: false, plan: Ok(nothing()), registry: Ok(String::new()),
        verify: Ok(json!({ "reclamations": [], "enseignesSansMoisFige": [], "brouillons": [] })) }
}
fn keys(change: impl FnOnce(&mut Input)) -> Vec<&'static str> { let mut i = input(); change(&mut i); class(&i).criteria.iter().map(|c| c.key).collect() }
fn files(f: &[&str]) -> Result<Vec<String>, String> { Ok(f.iter().map(|s| s.to_string()).collect()) }
fn amounts(body: &str) -> Result<String, String> { Ok(nothing().replace("Aucun montant ne change.", body)) }
fn third(body: &str) -> Result<String, String> { Ok(format!("{AMOUNTS}aucun montant ne change\n\n{THIRD}{body}\n")) }
const NO: [&str; 0] = [];

#[test]
fn nothing_met_is_ordinary_and_an_empty_declaration_has_no_criterion() {
    assert_eq!(keys(|_| {}), NO);
    assert_eq!(keys(|i| { i.declared = Ok(Some(String::new())); i.plan = Err("none".into()); i.verify = Err("none".into()); }), NO);
}
#[test]
fn the_declaration() {
    assert_eq!(keys(|i| i.declared = Ok(None)), ["declaration"]);
    assert_eq!(keys(|i| i.declared = Err("git".into())), ["declaration"]);
    for bad in ["@inconnu", "@montants oui", "@montants", "@tiers docs/T.md", "@verify v\n@montants", "@verify", "@tiers", "@proposition", "../x", "/x", "a/*", "@verify /a\n@verify /b"] { assert_eq!(keys(|i| i.declared = Ok(Some(bad.into()))), ["declaration"], "{bad}"); }
    assert_eq!(keys(|i| i.paths = files(&[".risk-paths"])), ["declaration"]);
    let first = |paths: &[&str], here: Result<Option<String>, String>| keys(|i| { i.declared = Ok(None); i.declared_here = here; i.paths = files(paths); });
    assert_eq!(first(&[".risk-paths"], Ok(Some(ALL.into()))), NO);
    assert_eq!(first(&[".risk-paths", "f.txt"], Ok(Some(ALL.into()))), ["declaration"]);
    assert_eq!(first(&[".risk-paths"], Ok(Some("@inconnu".into()))), ["declaration"]);
    assert_eq!(first(&[".risk-paths"], Ok(None)), ["declaration"]);
}
#[test]
fn the_paths() {
    assert_eq!(keys(|i| i.paths = files(&["gw/a.mjs"])), ["chemin"]);
    assert_eq!(keys(|i| i.paths = files(&["gwx/a.mjs", "a/gw/b"])), NO);
    assert_eq!(keys(|i| i.paths = Err("git".into())), ["diff"]);
}
#[test]
fn the_amounts_and_the_replay() {
    let row = "| Contrat | Mois | Avant | Après |\n|---|---|---|---|\n| C1 | 2026-08 | 1 200,50 € | |\n";
    let replay = |v: Value| json!({ "reclamations": [v], "enseignesSansMoisFige": [], "brouillons": [] });
    let same = replay(json!({ "contrat": "C1", "mois": "2026-08", "nature": "n", "avant": 1200.5, "apres": null }));
    assert_eq!(keys(|i| { i.plan = amounts(row); i.verify = Ok(same.clone()); }), ["montants"]);
    assert_eq!(keys(|i| i.plan = amounts(row)), ["montants", "rejeu"]);
    assert_eq!(keys(|i| i.verify = Ok(same.clone())), ["rejeu"]);
    assert_eq!(keys(|i| { i.plan = amounts(row); i.verify = Ok(replay(json!({ "contrat": "C1", "mois": "2026-08", "avant": 1200.5, "apres": 3 }))); }), ["montants", "rejeu"]);
    assert_eq!(keys(|i| { i.plan = amounts(row); i.verify = Ok(replay(json!({ "contrat": "C1" }))); }), ["montants", "verify"]);
    assert_eq!(keys(|i| i.verify = Ok(json!({ "reclamations": [], "enseignesSansMoisFige": ["Acme"], "brouillons": [] }))), ["rejeu"]);
    for bad in ["", "rien", "aucun montant ne change, sauf C1", "aucun montant ne change\n\nC1 change", "| Contrat | Mois |\n|---|---|\n| C1 | 08 |", "| Contrat | Mois | Avant | Après |\n|---|---|---|---|", "| Contrat | Mois | Avant | Après |\n|---|---|---|---|\n| C1 |"] { assert_eq!(keys(|i| i.plan = amounts(bad)), ["montants"], "{bad}"); }
    assert_eq!(keys(|i| i.plan = Ok(format!("{}{}", nothing(), nothing()))), ["montants", "tiers"]);
    assert_eq!(keys(|i| i.plan = Err("sans plan".into())), ["montants", "tiers"]);
}
#[test]
fn the_third_parties_and_the_drafts() {
    let row = |v: &str| format!("| plans | copie | {v} | D-1 |\n");
    let table = |rows: &str| format!("{HEAD_T}{rows}");
    let register = Ok(format!("# Registre\n\n{}\n\n## Autre\n\n{}", table(&row("a@x")), table("| autre | objet | o | D-2 |\n")));
    let of = |plan: &str| { let (p, r) = (third(plan), register.clone()); keys(|i| { i.plan = p; i.registry = r; }) };
    assert_eq!(of(&table(&row("a@x"))), NO);
    assert_eq!(of(&table(&row("b@x"))), ["tiers"]);
    assert_eq!(of(&table(&format!("{}{}", row("a@x"), row("b@x")))), ["tiers"]);
    assert_eq!(of(&table("| neuf | copie | a@x | D-1 |\n")), ["tiers"]);
    assert_eq!(of(&table("| plans | copie | | D-1 |\n")), ["tiers"]);
    assert_eq!(of("Une copie à b@x"), ["tiers"]);
    assert_eq!(of("| Champ | Valeur |\n|---|---|\n| copie | a@x |\n"), ["tiers"]);
    assert_eq!(keys(|i| i.registry = Err("absent".into())), ["tiers"]);
    assert_eq!(keys(|i| i.registry = Ok("| Flux | Champ |\n|---|---|\n| a | b |\n".into())), ["tiers"]);
    let drafts = |d: Value| keys(|i| i.verify = Ok(json!({ "reclamations": [], "enseignesSansMoisFige": [], "brouillons": d })));
    assert_eq!(drafts(json!([{ "objet": "o", "verdict": "conforme" }])), NO);
    assert_eq!(drafts(json!([{ "objet": "o", "verdict": "écart" }])), ["brouillons"]);
    assert_eq!(drafts(json!([{ "objet": "o", "verdict": "conforme" }, { "objet": "p", "verdict": "écart" }])), ["brouillons"]);
    for bad in [json!({ "objet": "o" }), json!({ "verdict": "conforme" }), json!({ "objet": " ", "verdict": "conforme" }), json!({ "objet": 1, "verdict": "conforme" }), json!({ "objet": "o", "verdict": true }), json!("o"), Value::Null] { assert_eq!(drafts(json!([bad])), ["verify"], "{bad}"); }
    assert_eq!(drafts(json!("rien")), ["verify"]);
}
#[test]
fn verify_s_output() {
    assert_eq!(keys(|i| i.verify = Err("absente".into())), ["verify"]);
    assert_eq!(keys(|i| i.verify = Ok(json!({ "reclamations": [], "brouillons": [] }))), ["verify"]);
    assert_eq!(keys(|i| i.verify = Ok(json!([]))), ["verify", "verify", "verify"]);
    assert_eq!(keys(|i| { i.declared = Ok(Some("@verify /v\n".into())); i.verify = Err("absente".into()); }), ["verify"]);
}
#[test]
fn a_proposition_is_held_to_its_paths_only() {
    let of = |paths: &[&str], declared: &str| { let p = files(paths); keys(|i| { i.proposition = true; i.paths = p; i.declared = Ok(Some(declared.into())); i.plan = Err("none".into()); i.verify = Err("none".into()); }) };
    assert_eq!(of(&["changes/a/prd.md"], ALL), NO);
    assert_eq!(of(&["changes/a/prd.md", "gw/a"], ALL), ["proposition"]);
    assert_eq!(of(&["changes/a"], "gw/\n"), ["proposition"]);
    assert_eq!(of(&[".risk-paths"], "@proposition .risk-paths\n"), ["proposition"]);
}
#[test]
fn only_what_verify_gave_says_so() {
    let by = |change: &dyn Fn(&mut Input)| { let mut i = input(); change(&mut i); class(&i).by_verify() };
    assert!(by(&|i| i.verify = Ok(json!({ "reclamations": [], "enseignesSansMoisFige": ["Acme"], "brouillons": [] }))));
    assert!(!by(&|i| i.verify = Err("absente".into())));
    assert!(!by(&|i| i.paths = files(&["gw/a"])));
}
