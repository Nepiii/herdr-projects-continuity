//! The class of risk as a pure module (docs/risk.md): the table of what each input gives, with no file read.
use serde_json::{json, Value};
use sw::risk::{class, Input};

const AMOUNTS: &str = "### Liste avant/après des montants\n\n";
const THIRD: &str = "### Ce que reçoit un tiers\n\n";
const HEAD_T: &str = "| Flux | Champ | Valeur | Source |\n|---|---|---|---|\n";
const ALL: &str = "gw/\n@montants lignes compte,mois\n@vide sansValidation ligne touchée sans validation\n@tiers docs/T.md envois\n@verify /v\n@proposition changes/\n";
fn nothing() -> String { format!("{AMOUNTS}Aucun montant ne change.\n\n{THIRD}aucun envoi, brouillon, fichier ni écran pour un tiers\n") }
fn input() -> Input {
    Input { declared: Ok(Some(ALL.into())), declared_here: Ok(Some(ALL.into())), paths: Ok(vec!["f.txt".into()]), blobs: Value::Null, proposition: false, plan: Ok(nothing()), registry: Ok(String::new()),
        verify: Ok(json!({ "lignes": [], "sansValidation": [], "envois": [] })), words: None }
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
    // A criterion in the older form (`@montants` alone, `@tiers <register>` alone) without this machine's words cannot be
    // read: every change of that repo is risky (older_form below).
    for bad in ["@inconnu", "@montants oui", "@montants", "@montants lignes", "@montants lignes compte,,mois", "@montants l a\n@montants l b", "@vide", "@vide sansValidation", "@vide sansValidation x", "@tiers docs/T.md", "@tiers docs/T.md a b", "@verify v\n@montants", "@verify", "@tiers", "@proposition", "../x", "/x", "a/*", "@verify /a\n@verify /b"] { assert_eq!(keys(|i| i.declared = Ok(Some(bad.into()))), ["declaration"], "{bad}"); }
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
    let row = "| Compte | Mois | Avant | Après |\n|---|---|---|---|\n| C1 | 2026-08 | 1 200,50 € | |\n";
    let replay = |v: Value| json!({ "lignes": [v], "sansValidation": [], "envois": [] });
    let same = replay(json!({ "compte": "C1", "mois": "2026-08", "nature": "n", "avant": 1200.5, "apres": null }));
    assert_eq!(keys(|i| { i.plan = amounts(row); i.verify = Ok(same.clone()); }), ["montants"]);
    assert_eq!(keys(|i| i.plan = amounts(row)), ["montants", "rejeu"]);
    assert_eq!(keys(|i| i.verify = Ok(same.clone())), ["rejeu"]);
    assert_eq!(keys(|i| { i.plan = amounts(row); i.verify = Ok(replay(json!({ "compte": "C1", "mois": "2026-08", "avant": 1200.5, "apres": 3 }))); }), ["montants", "rejeu"]);
    assert_eq!(keys(|i| { i.plan = amounts(row); i.verify = Ok(replay(json!({ "compte": "C1" }))); }), ["montants", "verify"]);
    assert_eq!(keys(|i| i.verify = Ok(json!({ "lignes": [], "sansValidation": ["Acme"], "envois": [] }))), ["rejeu"]);
    let said = |i: &mut Input| i.verify = Ok(json!({ "lignes": [], "sansValidation": ["Acme", "Globex"], "envois": [] }));
    let mut i = input(); said(&mut i);
    assert_eq!(class(&i).criteria[0].text, "ligne touchée sans validation : Acme, Globex", "in the declaration's words");
    for bad in ["", "rien", "aucun montant ne change, sauf C1", "aucun montant ne change\n\nC1 change", "| Compte | Mois |\n|---|---|\n| C1 | 08 |", "| Compte | Mois | Avant | Après |\n|---|---|---|---|", "| Compte | Mois | Avant | Après |\n|---|---|---|---|\n| C1 |"] { assert_eq!(keys(|i| i.plan = amounts(bad)), ["montants"], "{bad}"); }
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
    let drafts = |d: Value| keys(|i| i.verify = Ok(json!({ "lignes": [], "sansValidation": [], "envois": d })));
    assert_eq!(drafts(json!([{ "objet": "o", "verdict": "conforme" }])), NO);
    assert_eq!(drafts(json!([{ "objet": "o", "verdict": "écart" }])), ["brouillons"]);
    assert_eq!(drafts(json!([{ "objet": "o", "verdict": "conforme" }, { "objet": "p", "verdict": "écart" }])), ["brouillons"]);
    for bad in [json!({ "objet": "o" }), json!({ "verdict": "conforme" }), json!({ "objet": " ", "verdict": "conforme" }), json!({ "objet": 1, "verdict": "conforme" }), json!({ "objet": "o", "verdict": true }), json!("o"), Value::Null] { assert_eq!(drafts(json!([bad])), ["verify"], "{bad}"); }
    assert_eq!(drafts(json!("rien")), ["verify"]);
}
#[test]
fn verify_s_output() {
    assert_eq!(keys(|i| i.verify = Err("absente".into())), ["verify"]);
    assert_eq!(keys(|i| i.verify = Ok(json!({ "lignes": [], "envois": [] }))), ["verify"]);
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
    assert!(by(&|i| i.verify = Ok(json!({ "lignes": [], "sansValidation": ["Acme"], "envois": [] }))));
    assert!(!by(&|i| i.verify = Err("absente".into())));
    assert!(!by(&|i| i.paths = files(&["gw/a"])));
}

/// Synthetic words of this machine, for a declaration in the older form.
const WORDS: &str = "# a machine's words\n@montants lignes compte,mois\n@vide sansValidation ligne touchée sans validation\n@brouillons envois\n";
#[test]
fn a_declaration_in_the_older_form_is_read_as_before_with_this_machines_words() {
    use sw::risk::Declaration;
    let older = "gw/\n@montants\n@tiers docs/T.md\n@verify /v\n@proposition changes/\n";
    assert_eq!(Declaration::of(older, Some(WORDS)), Declaration::of(ALL, None), "the same declaration");
    // So the same class, criterion for criterion.
    let mut i = input(); i.declared = Ok(Some(older.into())); i.words = Some(WORDS.into());
    i.verify = Ok(json!({ "lignes": [], "sansValidation": ["Acme"], "envois": [{ "objet": "o", "verdict": "écart" }] }));
    let mut j = input(); j.verify = i.verify.clone();
    assert_eq!(class(&i), class(&j));
    assert_eq!(class(&i).criteria.iter().map(|c| c.key).collect::<Vec<_>>(), ["rejeu", "brouillons"]);
    // Without the words, or words that lack what the older line needs: unreadable, every change risky.
    for (words, d) in [(None, older), (Some("@vide a b\n"), "@montants\n@verify /v\n"), (Some("@montants l a\n"), "@tiers docs/T.md\n@verify /v\n"), (Some("@inconnu\n"), older)] {
        let mut i = input(); i.declared = Ok(Some(d.into())); i.words = words.map(String::from);
        assert_eq!(class(&i).criteria.iter().map(|c| c.key).collect::<Vec<_>>(), ["declaration"], "{words:?} {d}");
    }
    // The words of the machine are no declaration: `@brouillons` is no line of a repo's.
    assert!(Declaration::of("@brouillons envois\n", Some(WORDS)).is_err());
}

/// An older `@tiers` whose register's path holds spaces is read as before; the newer form's list is a last word with no
/// `/` and no `.`.
#[test]
fn an_older_register_path_with_spaces_is_read_as_before() {
    use sw::risk::Declaration;
    for path in ["docs/my rules/T.md", "docs/T T.md", "règles des tiers/registre.md"] {
        let d = Declaration::of(&format!("@tiers {path}\n@verify /v\n"), Some(WORDS)).unwrap_or_else(|e| panic!("{path}: {e}"));
        assert_eq!((d.third_parties.as_deref(), d.drafts.as_deref()), (Some(path), Some("envois")), "{path}");
        let mut i = input(); i.declared = Ok(Some(format!("@tiers {path}\n@verify /v\n"))); i.words = Some(WORDS.into());
        assert_eq!(class(&i).criteria.iter().map(|c| c.key).collect::<Vec<_>>(), NO, "{path}");
    }
    let d = Declaration::of("@tiers docs/my rules/T.md envois\n@verify /v\n", None).unwrap();
    assert_eq!((d.third_parties.as_deref(), d.drafts.as_deref()), (Some("docs/my rules/T.md"), Some("envois")));
}
/// This repo's own declaration holds the files that decide who may say yes to a merge, wherever that code moves: a change
/// to one of them alone never merges by itself.
#[test]
fn this_repos_guards_on_a_merges_yes_are_declared() {
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR"));
    let text = std::fs::read_to_string(root.join(".risk-paths")).unwrap();
    let d = sw::risk::declaration::Declaration::of(&text, None).unwrap();
    let mut left = vec![root.join("crates"), root.join("src")];
    let mut found = vec![];
    while let Some(dir) = left.pop() {
        for e in std::fs::read_dir(dir).unwrap().flatten() {
            let p = e.path();
            if p.is_dir() { left.push(p); continue; }
            if p.extension().is_none_or(|x| x != "rs") { continue; }
            let code = std::fs::read_to_string(&p).unwrap();
            for guard in ["fn approve(", "fn approve_with(", "fn approve_as(", "fn over_failed_check(", "pub fn ready(t: &Task, why: &str)"] {
                if !code.contains(guard) { continue; }
                let f = p.strip_prefix(root).unwrap().display().to_string();
                assert_eq!(keys(|i| { i.declared = Ok(Some(text.clone())); i.paths = files(&[&f]); }), ["chemin"], "{f} holds {guard} and is not in .risk-paths");
                assert!(d.risky(&f));
                found.push(guard);
            }
        }
    }
    assert_eq!(found.len(), 5, "each guard is found once: {found:?}");
}
