//! What a yes to a risky task covers: the criteria it was given to, whole, and none that only reads the same.
use super::*;

#[test]
fn a_yes_to_the_criteria_shown_does_not_cover_new_ones() {
    let w = kept(json!({ "merge.by": "you" }));
    declare(&w, Some("acme-gateway/\n"));
    let t = goes(&w, "", "acme-gateway/app.mjs", &[]);
    waits(&w, &t, "chemin");
    let was = t.at("risk").t("head");
    declare(&w, Some("acme-gateway/\n@montants lignes compte,mois\n@vide sansValidation ligne touchée sans validation\n@verify ~/v\n"));
    approve(t.s("id"), None, false).unwrap();
    let t = settle(t.s("id"));
    assert_eq!(t.s("stage"), "approval", "{}", json!(t)); assert!(!gh_log(&w).contains("pr merge"));
    assert_ne!(t.at("risk").s("head"), was);
    let keys: Vec<String> = t.at("risk").arr("criteria").iter().map(|c| c.t("key")).collect();
    assert_eq!(keys, ["chemin", "verify", "montants"]);
    // Shown now: the next yes covers them, also once main moved and verify has nothing for that head either.
    on_main(&w, "other.txt", "1\n");
    approve(t.s("id"), None, false).unwrap();
    assert_eq!(settle(t.s("id")).s("stage"), "done");
}
#[test]
fn a_yes_to_one_list_of_amounts_does_not_cover_another_of_the_same_length() {
    let w = kept(json!({ "merge.by": "you" }));
    declare(&w, Some("@montants lignes compte,mois\n@vide sansValidation ligne touchée sans validation\n@verify ~/v\n"));
    let t = goes(&w, ONE_CHANGES, "f.txt", &[]);
    assert_eq!(t.s("stage"), "approval");
    std::fs::write(w.base.join("prd.md"), ONE_CHANGES.replace("120,00", "999,00")).unwrap();
    approve(t.s("id"), None, false).unwrap();
    let t = settle(t.s("id"));
    assert_eq!(t.s("stage"), "approval", "{}", json!(t)); assert!(!gh_log(&w).contains("pr merge"));
}
/// The yes given with this verify's output, then another one for the head main's move makes.
fn asked_again(declared: &str, plan: &str, first: Value, then: Value) {
    let w = kept(json!({ "merge.by": "you" }));
    on_main(&w, "docs/rules/TIERS.md", TIERS);
    declare(&w, Some(declared));
    let says = |v: Value| { for (k, c) in verify(v).as_object().unwrap() { sw::store::settings::change::set_value(k, c, &sw::store::settings::lookup::Scope::you()).unwrap(); } };
    says(first);
    let t = goes(&w, plan, "f.txt", &[]);
    assert_eq!((t.s("stage"), t.at("risk").s("class")), ("approval", "risqué"), "{}", json!(t));
    let was = t.at("risk").t("head");
    on_main(&w, "other.txt", "1\n");
    says(then);
    approve(t.s("id"), None, false).unwrap();
    let t = settle(t.s("id"));
    assert_eq!(t.s("stage"), "approval", "{}", json!(t)); assert!(!gh_log(&w).contains("pr merge"));
    assert_ne!(t.at("risk").s("head"), was);
}
#[test]
fn a_yes_to_some_drafts_does_not_cover_others_that_read_the_same() {
    let (d, plan) = ("@tiers docs/rules/TIERS.md envois\n@verify ~/v\n", format!("# PRD\n\n{TIERS}"));
    let off = |o: &str, a: &str| json!({ "objet": o, "a": a, "verdict": "écart" });
    asked_again(d, &plan, json!({ "envois": [off("Plan, Facture", "x")] }), json!({ "envois": [off("Plan", "x"), off("Facture", "x")] }));
    asked_again(d, &plan, json!({ "envois": [off("Plan", "x")] }), json!({ "envois": [off("Plan", "y")] }));
}
#[test]
fn a_yes_to_a_replay_does_not_cover_another_that_reads_the_same() {
    let d = "@montants lignes compte,mois\n@vide sansValidation ligne touchée sans validation\n@verify ~/v\n";
    let of = |c: &str, m: &str| json!({ "compte": c, "mois": m, "avant": 1, "apres": 2 });
    asked_again(d, NONE_CHANGES, json!({ "lignes": [of("C · D", "E")], "sansValidation": [] }), json!({ "lignes": [of("C", "D · E")], "sansValidation": [] }));
    asked_again(d, NONE_CHANGES, json!({ "lignes": [], "sansValidation": ["A, B"] }), json!({ "lignes": [], "sansValidation": ["A", "B"] }));
}
/// A yes to a change of `file`, then that file says something else in the same task.
fn other_content(declared: Option<&str>, file: &str, key: &str) {
    let w = kept(json!({ "merge.by": "you" }));
    declare(&w, declared);
    let t = goes(&w, "", file, &[]);
    waits(&w, &t, key);
    let tree = std::path::PathBuf::from(t.s("worktree"));
    std::fs::write(tree.join(file), "a/\n").unwrap();
    git(&tree, &["commit", "-qam", "later"]);
    approve(t.s("id"), None, false).unwrap();
    waits(&w, &settle(t.s("id")), key);
}
#[test]
fn a_yes_to_a_file_does_not_cover_another_content_of_it() {
    other_content(Some("acme-gateway/\n"), "acme-gateway/app.mjs", "chemin");
    other_content(Some("acme-gateway/\n"), ".risk-paths", "declaration");
    other_content(None, "f.txt", "declaration");
    other_content(Some("@inconnu\n"), "f.txt", "declaration");
}
#[test]
fn a_yes_to_a_plan_that_cannot_be_read_does_not_cover_another_one() {
    let w = kept(json!({ "merge.by": "you" }));
    declare(&w, Some("@montants lignes compte,mois\n@vide sansValidation ligne touchée sans validation\n@verify ~/v\n"));
    let t = goes(&w, "# PRD\n\nRien.\n", "f.txt", &[]);
    assert_eq!(t.s("stage"), "approval");
    std::fs::write(w.base.join("prd.md"), "# PRD\n\nTout change.\n").unwrap();
    approve(t.s("id"), None, false).unwrap();
    assert_eq!(settle(t.s("id")).s("stage"), "approval");
}
