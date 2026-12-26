//! What a session whose `approve` or `approve --anyway` is refused is told (docs/who-speaks.md): under
//! `approve.coordinator yes` the way of the coordinator of the task's repo, for it to run itself, and nothing for Jean to
//! do; a yes the board keeps for Jean, and any without that setting, keep the words they had. No yes is taken here.
use super::*;
use common::pilot::{in_pane, ok, refused};

/// A task whose change touches a declared path (or, `risky` false, none), waiting at approval; `verdict`: its risk review's.
fn waits_at(yes: bool, risky: bool, verdict: Value) -> (World, String) {
    let w = kept(json!({ "merge.by": "you", "review.when": "repos" }));
    if yes { ok(&["set", "approve.coordinator", "yes"]); }
    declare(&w, Some("acme-gateway/\n"));
    let pass = json!({ "verdict": { "meets": true, "text": "Looked at it.", "findings": [] } });
    w.script(json!({ "worker": [change(if risky { "acme-gateway/app.mjs" } else { "f.txt" })], "reviewer": [pass], "qa": [{ "qa": {} }], "risk": [verdict] }));
    let id = add(&w, "", &[]);
    delegate(&id);
    let t = settle(&id);
    assert_eq!((t.s("stage"), t.at("risk").s("class")), ("approval", if risky { "risqué" } else { "ordinaire" }), "{}", json!(t));
    (w, id)
}
fn handled() -> Value { json!({ "verdict": { "meets": true, "text": "Réversible et prouvé.", "findings": [] } }) }
fn for_jean() -> Value {
    json!({ "verdict": { "meets": false, "text": "Supprime des lignes en production.", "findings": [{ "severity": "critical", "subject": "Supprime des lignes en production.", "where": "x", "category": "production", "proof": { "ran": "lu x", "saw": "DELETE" } }] } })
}
fn put(id: &str, v: Value) { sw::store::tasks::reopen(id, |t| { for (k, x) in obj(v) { t.insert(k, x); } Ok(sw::store::tasks::Change::Write) }).unwrap(); }
/// The agent of a task of another repo: its pane.
fn another_repos_agent(w: &World) -> String {
    let root = w.base.join("other");
    std::fs::create_dir_all(&root).unwrap();
    git(&root, &["init", "-q", "-b", "main"]);
    git(&root, &["commit", "-q", "--allow-empty", "-m", "init"]);
    w.script(json!({ "worker": [{ "status": "working" }] }));
    ok(&["add", "Waits for the other", "--repo", &root.display().to_string(), "--delegate"]);
    let t = settle("other/1");
    assert_eq!(t.s("stage"), "working", "{}", json!(t));
    t.at("link").t("pane")
}
/// Its `approve` and its `approve --anyway`, each refused, nothing changed: what each says.
fn both(id: &str) -> [String; 2] {
    let before = task(id);
    let said = [refused(&["approve", id]), refused(&["approve", id, "--anyway", "--why", "Jean : « j'approuve »"])];
    assert_eq!(task(id), before);
    said
}
/// The same, from an ordinary session: no terminal, no task's pane.
fn session(id: &str) -> [String; 2] { sw::who_speaks::set_terminal(Some(false)); let out = both(id); sw::who_speaks::set_terminal(Some(true)); out }
fn way(said: &[String], id: &str) {
    for e in said {
        assert!(e.starts_with(&format!("{id} was not merged: ")) && e.contains("herdr-projects coordinator --project proj tell \"") && e.contains("exact words"), "{e}");
        for gone in ["terminal", "the board:", "Jean's own", "Jean's approval", "herdr-projects approve"] { assert!(!e.contains(gone), "{gone}: {e}"); }
    }
}
fn as_before(said: &[String; 2], id: &str) {
    assert_eq!(said[0], format!("{id} was not merged: it is risky, and a risky task waits for Jean's approval, from Jean's own terminal or the board: herdr-projects approve {id}"));
    anyway_as_before(&said[1], id);
}
fn anyway_as_before(said: &str, id: &str) { assert_eq!(said, format!("{id} was not merged: approve --anyway, over a failed review or GitHub's failed checks, is Jean's own, from Jean's own terminal or the board.")); }
fn anyway(id: &str) -> String { sw::who_speaks::set_terminal(Some(false)); let e = refused(&["approve", id, "--anyway"]); sw::who_speaks::set_terminal(Some(true)); e }

#[test]
fn under_yes_a_tasks_agent_and_an_ordinary_session_are_told_the_way_of_the_coordinator_of_that_tasks_repo() {
    let (w, id) = waits_at(true, true, handled());
    way(&session(&id), &id);
    // The agent of a task of another repo: the coordinator is the one of the task to approve, not of its own.
    let pane = another_repos_agent(&w);
    in_pane(&w, &pane);
    let said = both(&id);
    in_pane(&w, "");
    way(&said, &id);
    assert!(task(&id).arr("coordinatorApprovals").is_empty() && !gh_log(&w).contains("pr merge"), "{}", gh_log(&w));
}
#[test]
fn under_yes_the_anyway_of_an_ordinary_task_whose_review_failed_goes_the_same_way() {
    let (_w, id) = waits_at(true, false, handled());
    let mut rv = task(&id).at("review").clone();
    rv["pass"] = json!(false);
    put(&id, json!({ "review": rv }));
    way(&[anyway(&id)], &id);
    assert_eq!(task(&id).s("stage"), "approval");
}
#[test]
fn without_the_setting_both_refusals_are_as_before() {
    let (w, id) = waits_at(false, true, handled());
    as_before(&session(&id), &id);
    let pane = another_repos_agent(&w);
    in_pane(&w, &pane);
    let said = both(&id);
    in_pane(&w, "");
    as_before(&said, &id);
}
#[test]
fn under_yes_a_yes_the_board_keeps_for_jean_keeps_its_way() {
    // a point only Jean lets pass
    { let (_w, id) = waits_at(true, true, for_jean()); as_before(&session(&id), &id); } // one world at a time
    // a class that is missing: no risk review could judge it
    let (_w, id) = waits_at(true, true, handled());
    let risk = task(&id).at("risk").clone();
    put(&id, json!({ "risk": null }));
    as_before(&session(&id), &id);
    put(&id, json!({ "risk": risk }));
    way(&session(&id), &id);
    // a change of the repo's own .herdr-projects.json, in a task autopilot added
    std::fs::write(std::path::Path::new(task(&id).s("worktree")).join(".herdr-projects.json"), "{}\n").unwrap();
    way(&session(&id), &id);
    put(&id, json!({ "autopilot": { "coordinator": "project:proj" } }));
    as_before(&session(&id), &id);
    put(&id, json!({ "autopilot": null }));
    // a plan, a pick, an agent's permission prompt, a stop at its tokens
    for state in [json!({ "stage": "plan", "plan": { "at": 1 } }), json!({ "stage": "pick" }), json!({ "stage": "asks", "kind": "permission" }), json!({ "stage": "stopped", "limitStop": { "what": "tokens" } })] {
        put(&id, state.clone());
        anyway_as_before(&anyway(&id), &id);
    }
}
