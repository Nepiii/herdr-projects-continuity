//! The risk review (docs/risk-review.md): a risky task is judged by a pass of its own at `reviewer.riskEffort` (`high`)
//! before it waits for its yes; the approval message, `board.notify` and `details` say which effort judged it; a
//! coordinator's yes needs it, passed at `high` at least; an ordinary task keeps its one review at the default effort.
use super::*;

/// DEMO-127's case: its review passed, its check is green, its QA conform, and it touches a declared path.
fn waits_at_approval(settings: Value, risk: Value) -> (World, String) {
    let mut s = json!({ "merge.by": "you", "review.when": "repos", "board.notify": "notify-me" });
    for (k, v) in settings.as_object().cloned().unwrap_or_default() { s[k] = v; }
    let w = kept(s);
    common::pilot::cli(&["set", "approve.coordinator", "yes"]).unwrap();
    declare(&w, Some("acme-gateway/\n"));
    let pass = json!({ "verdict": { "meets": true, "text": "Looked at it.", "findings": [] } });
    w.script(json!({ "worker": [change("acme-gateway/app.mjs")], "reviewer": [pass], "qa": [{ "qa": {} }], "risk": [risk] }));
    let id = add(&w, "", &[]);
    delegate(&id);
    let t = settle(&id);
    assert_eq!((t.s("stage"), t.at("risk").s("class")), ("approval", "risqué"), "{}", json!(t));
    (w, id)
}
fn started(w: &World, suffix: &str) -> Vec<String> { calls(w).into_iter().filter(|c| regex::Regex::new(&format!(r"^agent start \S+-{suffix} ")).unwrap().is_match(c)).collect() }
fn as_coordinator<T>(f: impl FnOnce() -> T) -> T { let _co = sw::who_speaks::from_afar("coordinator"); f() }
fn handled(why: &str) -> Value { json!({ "verdict": { "meets": true, "text": why, "findings": [] } }) }

#[test]
fn demo_127_a_risky_task_is_judged_at_high_effort_and_the_coordinator_gets_that_verdict() {
    let (w, id) = waits_at_approval(json!({}), handled("La migration est réversible et prouvée."));
    // The risk pass ran at high; the review before it kept the default effort.
    let risk = started(&w, "k");
    assert_eq!(risk.len(), 1, "{:?}", calls(&w));
    assert!(risk[0].contains("high"), "{risk:?}");
    let review = started(&w, "r");
    assert!(!review.is_empty() && review.iter().all(|c| !c.contains("high")), "{review:?}");
    let t = task(&id);
    let v = t.at("riskReview");
    assert_eq!((v.s("effort"), v.at("meets"), v.s("head")), ("high", &json!(true), t.s("reviewedHead")), "{v}");
    // What whoever says yes reads: the approval message, and `details`.
    assert!(t.s("msg").contains("Revue du risque (effort high") && t.s("msg").contains("risques maîtrisés"), "{}", t.s("msg"));
    let news = sw::coordinator::task_news::words_of(&t, sw::coordinator::task_news::news_of(&t));
    assert!(news.contains("is ready to approve (Revue du risque (effort high"), "{news}");
    let d = command("details", &parse(&["details".to_string(), id.clone()])).unwrap().0;
    assert_eq!(d.at("riskReview").s("effort"), "high", "{d}");
    // The coordinator's yes in Jean's place passes, and it merges.
    as_coordinator(|| approve(&id, None, false)).unwrap();
    assert_eq!(settle(&id).s("stage"), "done");
    assert!(gh_log(&w).contains("pr merge"), "{}", gh_log(&w));
}
#[test]
fn an_ordinary_task_keeps_its_one_review_at_the_default_effort() {
    let w = kept(json!({ "merge.by": "you", "review.when": "repos" }));
    declare(&w, Some("acme-gateway/\n"));
    w.script(json!({ "worker": [change("f.txt")], "reviewer": [handled("Fine.")], "qa": [{ "qa": {} }] }));
    let id = add(&w, "", &[]);
    delegate(&id);
    let t = settle(&id);
    assert_eq!((t.s("stage"), t.at("risk").s("class")), ("approval", "ordinaire"), "{}", json!(t));
    assert!(started(&w, "k").is_empty(), "{:?}", calls(&w));
    let review = started(&w, "r");
    assert!(!review.is_empty() && review.iter().all(|c| !c.contains("high")), "{review:?}");
    assert!(t.at("riskReview").is_null() && !t.s("msg").contains("Revue du risque"), "{}", json!(t));
    let news = sw::coordinator::task_news::words_of(&t, sw::coordinator::task_news::news_of(&t));
    assert!(news.ends_with("is ready to approve"), "{news}");
}
#[test]
fn risks_found_not_handled_refuse_the_coordinators_yes_and_jeans_own_passes() {
    let (w, id) = waits_at_approval(json!({}), json!({ "verdict": { "meets": false, "text": "La migration supprime une colonne sans sauvegarde.", "findings": [{ "severity": "critical", "subject": "Colonne supprimée", "where": "migrations/0042.sql", "proof": { "ran": "lu", "saw": "DROP COLUMN" } }] } }));
    assert!(task(&id).s("msg").contains("risques NON maîtrisés, 1 point(s)"), "{}", task(&id).s("msg"));
    let e = as_coordinator(|| approve(&id, None, false)).err().expect("refused").msg;
    assert!(e.contains("not handled") && e.contains("effort high"), "{e}");
    assert!(as_coordinator(|| approve(&id, None, true)).is_err(), "--anyway does not pass over it");
    approve(&id, None, false).unwrap(); // Jean's own
    assert_eq!(settle(&id).s("stage"), "done");
    assert!(gh_log(&w).contains("pr merge"), "{}", gh_log(&w));
}
#[test]
fn a_risk_review_below_high_is_no_ground_for_a_coordinators_yes() {
    let (w, id) = waits_at_approval(json!({ "reviewer.riskEffort": "low" }), handled("Rien."));
    assert!(started(&w, "k")[0].contains("low"), "{:?}", calls(&w));
    assert_eq!(task(&id).at("riskReview").s("effort"), "low");
    let e = as_coordinator(|| approve(&id, None, false)).err().expect("refused").msg;
    assert!(e.contains("below high"), "{e}");
}
