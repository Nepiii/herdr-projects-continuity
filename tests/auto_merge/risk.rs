//! The class of risk (docs/risk.md): a risky task waits at `approval` with its criteria and is told with its proofs, an
//! ordinary one merges by itself, a proposition is held to its own paths, and a new head is classed again.
use crate::common;
use common::*;
use serde_json::{json, Value};
use sw::actions::finish_line::approve;
use sw::cli::{flags::parse, tasks::command};
use sw::json::*;

/// A coordinator's yes, under `approve.coordinator yes`.
mod coordinator;
/// Its space closed (its agent asleep): the reviews run all the same, and one with no verdict is asked again.
mod asleep;
/// verify's output of an earlier commit.
mod earlier;
/// The risk review, at a high effort, before a yes.
mod effort;
/// Whose yes a risky task takes.
mod jean;
/// Only a point of Jean's own keeps a negative risk review for Jean.
mod points;
/// origin/main, read again before a merge.
mod reread;
/// What a session that may not say yes is told.
mod session_way;
/// What a yes covers.
mod yes;

const NONE_CHANGES: &str = "# PRD\n\n### Liste avant/après des montants\n\naucun montant ne change\n\n## Fin\n";
const ONE_CHANGES: &str = "# PRD\n\n### Liste avant/après des montants\n\n| Compte | Mois | Montant avant | Montant après |\n|---|---|---|---|\n| C1 | 2026-08 | 100,00 € | 120,00 € |\n";
const TIERS: &str = "### Ce que reçoit un tiers\n\n| Flux | Champ | Valeur | Source |\n|---|---|---|---|\n| plans | destinataires | a@client.example | D-1 |\n";

fn kept(settings: Value) -> World {
    let mut s = json!({ "review.when": "never", "merge.by": "itself" });
    for (k, v) in settings.as_object().cloned().unwrap_or_default() { s[k] = v; }
    let w = world_with(Opts { repo: true, origin: true, settings: s, ..Default::default() });
    w.gh_says(json!({ "origin": w.base.join("origin.git").display().to_string() }));
    w
}
/// What origin's main declares; None: no declaration there.
fn declare(w: &World, text: Option<&str>) {
    match text { Some(t) => std::fs::write(w.root.join(".risk-paths"), t).unwrap(), None => { let _ = std::fs::remove_file(w.root.join(".risk-paths")); } }
    push(w);
}
fn push(w: &World) { git(&w.root, &["add", "-A"]); git(&w.root, &["commit", "-q", "--allow-empty", "-m", "declared"]); git(&w.root, &["push", "-q", "origin", "main"]); }
fn on_main(w: &World, file: &str, text: &str) { let p = w.root.join(file); std::fs::create_dir_all(p.parent().unwrap()).unwrap(); std::fs::write(p, text).unwrap(); push(w); }
fn add(w: &World, plan: &str, more: &[&str]) -> String {
    let file = w.base.join("prd.md");
    std::fs::write(&file, plan).unwrap();
    let (root, file) = (w.root_str(), file.display().to_string());
    let mut a = vec!["add", "T", "--repo", root.as_str()];
    if !plan.is_empty() { a.extend(["--plan", file.as_str()]); }
    a.extend(more);
    command("add", &parse(&a.iter().map(|s| s.to_string()).collect::<Vec<_>>())).unwrap().0.t("id")
}
fn change(file: &str) -> Value { json!({ "files": { file: "v1\n" }, "commit": "v1", "note": "Did v1." }) }
/// The task, its agent's one turn done, as far as it goes by itself.
fn goes(w: &World, plan: &str, file: &str, more: &[&str]) -> Obj {
    w.script(json!({ "worker": [change(file)] }));
    let id = add(w, plan, more);
    delegate(&id);
    settle(&id)
}
/// A check that leaves what `verify` would, for the head it runs on.
fn verify(out: Value) -> Value { json!({ "check.command": format!("mkdir -p $HOME/v && echo '{out}' > $HOME/v/$(git rev-parse HEAD).json") }) }
fn waits(w: &World, t: &Obj, key: &str) {
    assert_eq!(t.s("stage"), "approval", "{}", json!(t));
    assert!(!gh_log(w).contains("pr merge"), "{}", gh_log(w));
    let keys: Vec<String> = t.at("risk").arr("criteria").iter().map(|c| c.t("key")).collect();
    assert_eq!(keys, vec![key], "{}", t.at("risk"));
}
fn merged(t: &Obj) { assert_eq!(t.s("stage"), "done", "{}", json!(t)); assert_eq!(t.at("risk").s("class"), "ordinaire"); }

#[test]
fn a_change_under_a_declared_path_waits() {
    let w = kept(json!({}));
    declare(&w, Some("acme-gateway/\n"));
    waits(&w, &goes(&w, "", "acme-gateway/app.mjs", &[]), "chemin");
}
#[test]
fn a_file_moved_out_of_a_declared_path_waits() {
    let w = kept(json!({ "merge.by": "you" }));
    on_main(&w, "acme-gateway/app.mjs", "un\ndeux\ntrois\nquatre\n");
    declare(&w, Some("acme-gateway/\n"));
    let t = goes(&w, "", "f.txt", &[]);
    assert_eq!(t.at("risk").s("class"), "ordinaire", "{}", t.at("risk"));
    let tree = std::path::PathBuf::from(t.s("worktree"));
    git(&tree, &["mv", "acme-gateway/app.mjs", "app.mjs"]); git(&tree, &["commit", "-qm", "moved"]);
    approve(t.s("id"), None, false).unwrap();
    waits(&w, &settle(t.s("id")), "chemin");
}
#[test]
fn a_plan_with_an_amount_that_changes_waits() {
    let w = kept(verify(json!({ "lignes": [{ "compte": "C1", "mois": "2026-08", "nature": "x", "avant": 100, "apres": 120 }], "sansValidation": [] })));
    declare(&w, Some("@montants lignes compte,mois\n@vide sansValidation ligne touchée sans validation\n@verify ~/v\n"));
    waits(&w, &goes(&w, ONE_CHANGES, "f.txt", &[]), "montants");
}
#[test]
fn a_plan_without_the_amounts_section_or_no_plan_at_all_waits() {
    let w = kept(verify(json!({ "lignes": [], "sansValidation": [] })));
    declare(&w, Some("@montants lignes compte,mois\n@vide sansValidation ligne touchée sans validation\n@verify ~/v\n"));
    waits(&w, &goes(&w, "# PRD\n\nOn change les montants.\n", "f.txt", &[]), "montants");
    waits(&w, &goes(&w, "", "g.txt", &[]), "montants");
}
#[test]
fn no_output_of_verify_where_it_is_declared_waits_and_so_does_one_that_cannot_be_read() {
    let w = kept(json!({}));
    declare(&w, Some("@montants lignes compte,mois\n@vide sansValidation ligne touchée sans validation\n@verify ~/v\n"));
    waits(&w, &goes(&w, NONE_CHANGES, "f.txt", &[]), "verify");
    sw::store::settings::change::set_value("check.command", &json!("mkdir -p $HOME/v && echo '{' > $HOME/v/$(git rev-parse HEAD).json"), &sw::store::settings::lookup::Scope::you()).unwrap();
    waits(&w, &goes(&w, NONE_CHANGES, "g.txt", &[]), "verify");
}
#[test]
fn a_third_party_table_that_adds_a_copy_waits_and_the_one_in_force_merges() {
    let w = kept(verify(json!({ "envois": [{ "objet": "Plan", "verdict": "conforme" }] })));
    on_main(&w, "docs/rules/TIERS.md", TIERS);
    declare(&w, Some("@tiers docs/rules/TIERS.md envois\n@verify ~/v\n"));
    let copy = format!("# PRD\n\n{TIERS}| plans | copie | b@client.example | D-2 |\n");
    waits(&w, &goes(&w, &copy, "f.txt", &[]), "tiers");
    merged(&goes(&w, &format!("# PRD\n\n{TIERS}"), "g.txt", &[]));
}
#[test]
fn a_change_of_the_declaration_waits() {
    let w = kept(json!({}));
    declare(&w, Some("acme-gateway/\n"));
    waits(&w, &goes(&w, "", ".risk-paths", &[]), "declaration");
}
#[test]
fn a_repo_with_no_declaration_waits_and_so_does_one_that_cannot_be_read() {
    let w = kept(json!({}));
    declare(&w, None);
    waits(&w, &goes(&w, "", "f.txt", &[]), "declaration");
    declare(&w, Some("@inconnu\n"));
    waits(&w, &goes(&w, "", "g.txt", &[]), "declaration");
}
#[test]
fn an_ordinary_task_merges_by_itself() {
    let w = kept(verify(json!({ "lignes": [], "sansValidation": [] })));
    declare(&w, Some("acme-gateway/\n@montants lignes compte,mois\n@vide sansValidation ligne touchée sans validation\n@verify ~/v\n"));
    merged(&goes(&w, NONE_CHANGES, "f.txt", &[]));
}
#[test]
fn the_first_declaration_alone_merges_and_with_anything_else_it_waits() {
    let w = kept(json!({}));
    declare(&w, None);
    w.script(json!({ "worker": [{ "files": { ".risk-paths": "a/\n", "f.txt": "1\n" }, "commit": "1", "note": "Did." }] }));
    let id = add(&w, "", &[]);
    delegate(&id);
    waits(&w, &settle(&id), "declaration");
    w.script(json!({ "worker": [{ "files": { ".risk-paths": "a/\n" }, "commit": "1", "note": "Did." }] }));
    let id = add(&w, "", &[]);
    delegate(&id);
    merged(&settle(&id));
}
#[test]
fn a_proposition_that_lists_amounts_merges_by_itself_and_one_that_touches_the_app_is_sent_back() {
    let w = kept(json!({}));
    declare(&w, Some("@montants lignes compte,mois\n@vide sansValidation ligne touchée sans validation\n@verify ~/v\n@proposition changes/\n"));
    // its change holds a copy of its plan (docs/qa.md)
    w.script(json!({ "worker": [{ "files": { "changes/tck-1/prd.md": ONE_CHANGES }, "commit": "v1", "note": "Did v1." }] }));
    let first = add(&w, ONE_CHANGES, &["--proposition"]);
    delegate(&first);
    merged(&settle(&first));
    let before = gh_log(&w).matches("pr merge").count();
    w.script(json!({ "worker": [{ "files": { "src/app.js": "1\n", "changes/tck-2/prd.md": "x\n" }, "commit": "1", "note": "Did." }] }));
    let id = add(&w, ONE_CHANGES, &["--proposition"]);
    delegate(&id);
    let t = settle(&id);
    assert_eq!(strings(t.at("autoRounds").at("why")).first().map(String::as_str), Some("check"), "{}", json!(t));
    assert_eq!((t.s("stage"), t.at("failure").s("stage")), ("failed", "check")); assert!(t.at("failure").s("detail").contains("src/app.js"), "{}", t.at("failure"));
    assert!(!t.at("failure").s("detail").contains("changes/tck-2"));
    assert_eq!(gh_log(&w).matches("pr merge").count(), before);
}
#[test]
fn a_proposition_goes_back_where_no_path_is_declared_for_it_and_waits_where_nothing_is_declared() {
    let w = kept(json!({}));
    declare(&w, Some("a/\n"));
    let t = goes(&w, ONE_CHANGES, "src/app.js", &["--proposition"]);
    assert_eq!((t.s("stage"), t.at("failure").s("stage")), ("failed", "check"), "{}", json!(t));
    declare(&w, None);
    waits(&w, &goes(&w, ONE_CHANGES, "changes/tck-3/prd.md", &["--proposition"]), "declaration");
}
#[test]
fn a_proposition_whose_path_is_declared_no_more_when_it_merges_goes_back() {
    let w = kept(json!({ "merge.by": "you", "workspace.from": "develop" }));
    declare(&w, Some("@proposition changes/\n"));
    git(&w.root, &["push", "-q", "origin", "main:develop"]);
    git(&w.root, &["fetch", "-q", "origin"]);
    let t = goes(&w, "", "changes/a/prd.md", &["--proposition"]);
    assert_eq!((t.s("stage"), t.at("risk").s("class")), ("approval", "ordinaire"), "{}", json!(t));
    declare(&w, Some("a/\n"));
    git(&w.root, &["fetch", "-q", "origin"]);
    w.gh_says(json!({ "origin": w.base.join("origin.git").display().to_string(), "view": { "baseRefName": "develop" } }));
    approve(t.s("id"), None, false).unwrap();
    let t = settle(t.s("id"));
    assert_eq!((t.s("stage"), t.at("failure").s("stage")), ("failed", "check"), "{}", json!(t));
    assert!(!gh_log(&w).contains("pr merge"));
}
#[test]
fn a_draft_with_no_object_is_no_proof() {
    let w = kept(verify(json!({ "envois": [{ "verdict": "conforme" }] })));
    on_main(&w, "docs/rules/TIERS.md", TIERS);
    declare(&w, Some("@tiers docs/rules/TIERS.md envois\n@verify ~/v\n"));
    waits(&w, &goes(&w, &format!("# PRD\n\n{TIERS}"), "f.txt", &[]), "verify");
}
#[test]
fn origin_main_declares_whatever_origin_head_points_to() {
    let w = kept(json!({ "workspace.from": "origin/main" }));
    git(&w.root, &["push", "-q", "origin", "main:develop"]);
    declare(&w, Some("acme-gateway/\n"));
    git(&w.root, &["fetch", "-q", "origin"]);
    git(&w.root, &["symbolic-ref", "refs/remotes/origin/HEAD", "refs/remotes/origin/develop"]);
    waits(&w, &goes(&w, "", "acme-gateway/app.mjs", &[]), "chemin");
}
#[test]
fn a_build_that_verify_reclasses_waits_with_its_choices_to_be_confirmed() {
    let w = kept(verify(json!({ "lignes": [{ "compte": "C9", "mois": "2026-08", "nature": "x", "avant": 10, "apres": 12 }], "sansValidation": [] })));
    declare(&w, Some("@montants lignes compte,mois\n@vide sansValidation ligne touchée sans validation\n@verify ~/v\n"));
    w.script(json!({ "worker": [change("f.txt")] }));
    let id = add(&w, NONE_CHANGES, &[]);
    sw::store::tasks::patch(&id, |t| { t.put("choix", json!([{ "n": 1, "of": t.s("id"), "question": "Q?", "option": "O", "aConfirmer": null }])); }).unwrap();
    delegate(&id);
    let t = settle(&id);
    waits(&w, &t, "rejeu");
    assert_eq!(t.arr("choix")[0].at("aConfirmer"), &json!(true));
    assert!(t.at("risk").arr("criteria")[0].s("text").contains("C9"));
}
#[test]
fn a_head_that_changes_after_the_class_is_classed_again_before_the_merge() {
    let w = kept(json!({ "merge.by": "you" }));
    declare(&w, Some("acme-gateway/\n"));
    let t = goes(&w, "", "f.txt", &[]);
    assert_eq!((t.s("stage"), t.at("risk").s("class")), ("approval", "ordinaire"), "{}", json!(t));
    let (id, tree) = (t.t("id"), std::path::PathBuf::from(t.s("worktree")));
    std::fs::create_dir_all(tree.join("acme-gateway")).unwrap();
    std::fs::write(tree.join("acme-gateway/x.mjs"), "1\n").unwrap();
    git(&tree, &["add", "-A"]); git(&tree, &["commit", "-qm", "later"]);
    approve(&id, None, false).unwrap();
    let t = settle(&id);
    waits(&w, &t, "chemin");
    assert_eq!(t.at("risk").s("head"), git(&tree, &["rev-parse", "HEAD"]).trim());
    // The yes to a risky task, its criteria seen, merges it, also once main moved.
    on_main(&w, "other.txt", "1\n");
    approve(&id, None, false).unwrap();
    let t = settle(&id);
    assert_eq!(t.s("stage"), "done", "{}", json!(t));
}
#[test]
fn a_risky_task_stays_where_it_is_when_merge_by_itself_is_set_again() {
    let w = kept(json!({}));
    declare(&w, Some("acme-gateway/\n"));
    let t = goes(&w, "", "acme-gateway/app.mjs", &[]);
    sw::store::settings::change::set_value("merge.by", &json!("itself"), &sw::store::settings::lookup::Scope::task(&t)).unwrap();
    sw::housekeeping::housekeeping(&w.socket, sw::housekeeping::Force::Yes);
    waits(&w, &settle(t.s("id")), "chemin");
}
#[test]
fn a_risky_task_is_told_with_its_criteria_its_proofs_and_the_command() {
    let w = kept(verify(json!({ "lignes": [{ "compte": "C9", "mois": "2026-08", "nature": "x", "avant": 10, "apres": 12 }], "sansValidation": [] })));
    declare(&w, Some("@montants lignes compte,mois\n@vide sansValidation ligne touchée sans validation\n@verify ~/v\n"));
    let t = goes(&w, NONE_CHANGES, "f.txt", &[]);
    let id = t.t("id");
    // Told from here on.
    sw::store::settings::change::set_value("board.notify", &json!("tell-me"), &sw::store::settings::lookup::Scope::you()).unwrap();
    sw::store::tasks::patch(&id, |t| { t.put("notice", Value::Null); }).unwrap();
    sw::housekeeping::housekeeping(&w.socket, sw::housekeeping::Force::Yes);
    let told = std::cell::RefCell::new(vec![]);
    sw::runner::drain_jobs(&|job, _, extra| if job == "notify" { told.borrow_mut().push(extra.join("\n")); });
    let told = told.borrow().join("\n\n");
    let out = w.base.join("home/v").join(format!("{}.json", t.at("risk").s("head"))).display().to_string();
    let plan = w.base.join("prd.md").display().to_string();
    for part in ["HERDR_PROJECTS_EVENT=ready to approve", "C9", out.as_str(), plan.as_str(), format!("herdr-projects approve {id}").as_str()] { assert!(told.contains(part), "{part}\n{told}"); }
    assert!(t.s("msg").contains(&format!("herdr-projects approve {id}")), "{}", t.s("msg"));
    let d = command("details", &parse(&["details".to_string(), id])).unwrap().0;
    assert_eq!(d.at("risk").s("class"), "risqué");
}

#[test]
fn a_plan_amended_in_the_branch_is_classed_again_at_that_head() {
    let keys = |amended: bool| {
        let w = kept(json!({}));
        declare(&w, Some("@montants lignes compte,mois\n@vide sansValidation ligne touchée sans validation\n@verify /nowhere\n"));
        on_main(&w, "changes/x/prd.md", NONE_CHANGES);
        let id = add(&w, NONE_CHANGES, &[]);
        let more = if amended { "\n## Amendement A1\n\n### Liste avant/après des montants\n\n| Compte | Mois | Montant avant | Montant après |\n|---|---|---|---|\n| C1 | 2026-08 | 100,00 € | 120,00 € |\n" } else { "" };
        w.script(json!({ "worker": [{ "files": { "changes/x/prd.md": format!("{NONE_CHANGES}{more}"), "f.txt": "1\n" }, "commit": "v1", "note": "Did." }] }));
        delegate(&id);
        let t = settle(&id);
        assert!(t.at("qa").b("conform"), "{}", t.at("qa"));
        assert_eq!(t.at("risk").s("head"), t.s("reviewedHead"));
        t.at("risk").arr("criteria").iter().map(|c| c.t("key")).collect::<Vec<_>>()
    };
    assert_eq!(keys(false), ["verify"]);
    assert_eq!(keys(true), ["verify", "montants"]);
}
