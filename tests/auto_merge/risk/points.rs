//! A risk review that found the risks not handled keeps the yes for Jean only for a point of Jean's own (his rule of
//! 08/12/2026, finish/risk_review.rs): DEMO-172's point, a fingerprint to pin again, goes back to the agent, then the
//! coordinator merges it `--anyway` with its reason, GitHub's checks green; a write in production outside the migration
//! command stays Jean's and is told to `board.notify` with the point and how to approve; risks handled are as they were.
use super::*;
use sw::actions::finish_line::approve_with;
use sw::finish::risk_review::{jeans_point, message, read};

/// A risky task, its review passed, its QA conform, judged by the risk verdicts given in turn, one for each round.
fn waits(settings: Value, risks: &[Value]) -> (World, String) {
    let mut s = json!({ "merge.by": "you", "review.when": "repos", "board.notify": "notify-me" });
    for (k, v) in settings.as_object().cloned().unwrap_or_default() { s[k] = v; }
    let w = kept(s);
    common::pilot::cli(&["set", "approve.coordinator", "yes"]).unwrap();
    declare(&w, Some("acme-gateway/\n"));
    let n = risks.len();
    let worker: Vec<Value> = (0..n).map(|i| json!({ "files": { "acme-gateway/app.mjs": format!("v{i}\n") }, "commit": format!("v{i}"), "note": "Did it." })).collect();
    let pass = json!({ "verdict": { "meets": true, "text": "Looked at it.", "findings": [] } });
    w.script(json!({ "worker": worker, "reviewer": vec![pass; n], "qa": vec![json!({ "qa": {} }); n], "risk": risks }));
    let id = add(&w, "", &[]);
    delegate(&id);
    let t = settle(&id);
    assert_eq!((t.s("stage"), t.at("risk").s("class")), ("approval", "risqué"), "{}", json!(t));
    (w, id)
}
fn as_coordinator<T>(f: impl FnOnce() -> T) -> T { let _co = sw::who_speaks::from_afar("coordinator"); f() }
fn verdict(text: &str, finding: Value) -> Value { json!({ "verdict": { "meets": false, "text": text, "findings": [finding] } }) }
/// DEMO-172: the migration is safe, its one major point is an order of work.
fn demo_172() -> Value {
    verdict("La migration est sûre. La vérification modifiée change une empreinte épinglée par l'intervention demo-02.", json!({ "severity": "major", "subject": "L'empreinte épinglée par l'intervention demo-02 change : il faudra la réépingler.", "where": "scripts/verify.mjs", "category": "aucune", "proof": { "ran": "node scripts/verify.mjs", "saw": "empreinte différente" } }))
}
fn prod_write() -> Value {
    verdict("Le script de reprise supprime des lignes en production.", json!({ "severity": "critical", "subject": "Le script de reprise supprime des lignes en production sans la commande migration.", "where": "scripts/reprise.mjs", "category": "production", "proof": { "ran": "lu scripts/reprise.mjs", "saw": "DELETE FROM regularisations" } }))
}
/// Risks not handled, said in its text only: no point listed.
fn no_point() -> Value { json!({ "verdict": { "meets": false, "text": "Le script de reprise supprime des lignes en production.", "findings": [] } }) }
/// `board.notify`'s commands for the task's last event, told again.
fn told(id: &str) -> Vec<Vec<String>> {
    sw::store::tasks::set(id, json!({ "notice": null })).unwrap();
    sw::notify::notify_pass(&[task(id)]);
    let ran = std::cell::RefCell::new(vec![]);
    sw::runner::drain_jobs(&|job, _, env| if job == "notify" { ran.borrow_mut().push(env.to_vec()); });
    ran.into_inner()
}
fn title(env: &[String]) -> String { env.iter().find_map(|x| x.strip_prefix("HERDR_PROJECTS_TITLE=")).unwrap_or("").to_string() }

#[test]
fn demo_172_an_order_of_work_goes_back_to_the_agent_then_the_coordinator_merges_it_anyway_with_its_reason() {
    let (w, id) = waits(json!({ "review.rounds": 1 }), &[demo_172(), demo_172()]);
    let t = task(&id);
    // Back to the agent once (review.rounds), on its points, then at its yes.
    assert_eq!(t.i("riskRounds"), 1, "{}", json!(t));
    assert!(t.at("autoRounds").arr("why").contains(&json!("risk")), "{}", t.at("autoRounds"));
    let said = message(t.at("riskReview"));
    assert!(said.contains("demo-02") && said.contains("node scripts/verify.mjs"), "{said}");
    assert!(t.s("msg").contains("risques NON maîtrisés") && t.s("msg").contains("Aucun point réservé à Jean"), "{}", t.s("msg"));
    // Not Jean's: the coordinator's message asking Jean for it would be held back.
    assert_eq!(sw::coordinator::jeans_own::why(&t), None);
    let e = as_coordinator(|| approve(&id, None, false)).err().expect("a failed review: --anyway").msg;
    assert!(e.contains("None of its points is Jean's own") && e.contains("--anyway --why"), "{e}");
    let e = as_coordinator(|| approve_with(&id, None, true, " ")).err().expect("its reason is asked").msg;
    assert!(e.contains("say why"), "{e}");
    let why = "Migration sûre ; l'empreinte se réépingle après la fusion.";
    as_coordinator(|| approve_with(&id, None, true, why)).unwrap();
    let kept = task(&id).arr("coordinatorApprovals").to_vec();
    assert_eq!((kept.len(), kept[0].at("anyway"), kept[0].s("why")), (1, &json!(true), why), "{kept:?}");
    assert_eq!(settle(&id).s("stage"), "done");
    assert!(gh_log(&w).contains("pr merge"), "{}", gh_log(&w));
}
#[test]
fn over_failed_checks_the_coordinators_anyway_on_a_negative_risk_review_is_refused() {
    let (_w, id) = waits(json!({ "review.rounds": 0 }), &[demo_172()]);
    assert_eq!(task(&id).i("riskRounds"), 0);
    sw::store::tasks::set(&id, json!({ "prFailure": { "remoteKind": "checks", "checks": ["ci"], "title": "Checks failed", "detail": "ci" } })).unwrap();
    let e = as_coordinator(|| approve_with(&id, None, true, "raison")).err().expect("its CI is red").msg;
    assert!(e.contains("checks green") && e.contains("herdr-projects fix"), "{e}");
}
#[test]
fn a_write_in_production_outside_the_migration_command_stays_jeans_and_is_told_off_the_board() {
    let (w, id) = waits(json!({}), &[prod_write()]);
    let t = task(&id);
    assert_eq!(t.i("riskRounds"), 0, "Jean's point does not go back by itself");
    assert!(t.s("msg").contains("Point pour Jean (écriture ou suppression en production"), "{}", t.s("msg"));
    assert_eq!(sw::coordinator::jeans_own::why(&t), Some("risk"));
    let e = as_coordinator(|| approve_with(&id, None, true, "raison")).err().expect("Jean's own").msg;
    assert!(e.contains("only Jean lets pass") && e.contains(&format!("herdr-projects approve {id}")), "{e}");
    // Told off the board: the task, the point in one sentence, and how Jean approves.
    let ran = told(&id);
    let env = ran.iter().find(|e| e.contains(&format!("HERDR_PROJECTS_ID={id}"))).unwrap_or_else(|| panic!("{ran:?}"));
    let said = title(env);
    for words in ["sans la commande migration", "Jean approuve", &sw::board::keys::key_name("yes"), &format!("herdr-projects approve {id}")] { assert!(said.contains(words), "{words}: {said}"); }
    approve(&id, None, false).unwrap(); // Jean's own
    assert_eq!(settle(&id).s("stage"), "done");
    assert!(gh_log(&w).contains("pr merge"), "{}", gh_log(&w));
}
#[test]
fn risks_handled_are_as_they_were() {
    let (_w, id) = waits(json!({}), &[json!({ "verdict": { "meets": true, "text": "La migration est réversible et prouvée.", "findings": [] } })]);
    let t = task(&id);
    assert_eq!(t.i("riskRounds"), 0);
    assert!(t.s("msg").contains("risques maîtrisés") && !t.s("msg").contains("Point pour Jean") && !t.s("msg").contains("Aucun point"), "{}", t.s("msg"));
    let said = title(told(&id).first().expect("told"));
    assert!(said.ends_with(&format!("herdr-projects approve {id}")) && !said.contains("Jean approuve"), "{said}");
    as_coordinator(|| approve(&id, None, false)).unwrap();
    assert_eq!(settle(&id).s("stage"), "done");
}
#[test]
fn a_point_is_jeans_with_his_category_and_its_proof_or_with_none_the_board_knows() {
    let proof = json!({ "ran": "psql --dry-run", "saw": "UPDATE 12" });
    assert!(jeans_point(&json!({ "category": "production", "proof": proof })));
    assert!(!jeans_point(&json!({ "category": "production", "proof": { "ran": "", "saw": "" } })), "no proof of execution: not his");
    assert!(!jeans_point(&json!({ "category": "aucune", "proof": proof })));
    assert!(jeans_point(&json!({ "subject": "Colonne supprimée" })), "unclassed: his");
    assert!(jeans_point(&json!({ "category": "autre chose", "proof": proof })));
    let v = read(&json!({ "commit": "abc1234def", "meets": false, "text": "Non.", "findings": [{ "severity": "major", "subject": "x", "category": " Tiers ", "proof": proof }] }).to_string(), "abc1234def").unwrap().unwrap();
    assert_eq!(v.at("findings")[0].s("category"), "tiers");
}
#[test]
fn a_negative_risk_review_with_no_point_is_asked_once_more_then_stays_jeans_and_is_told_off_the_board() {
    let (w, id) = waits(json!({ "review.rounds": 1 }), &[no_point(), no_point()]);
    let t = task(&id);
    // Refused, reviewed once more by one told why, refused again: no verdict, and nothing went back to the agent.
    let risk_starts = calls(&w).into_iter().filter(|c| regex::Regex::new(r"^agent start \S+-k(-\d+)? ").unwrap().is_match(c)).count();
    assert_eq!(risk_starts, 2, "{:?}", calls(&w));
    assert!(t.at("riskReview").s("error").contains("findings is empty"), "{}", t.at("riskReview"));
    assert_eq!(t.i("riskRounds"), 0, "{}", json!(t));
    assert_eq!(sw::coordinator::jeans_own::why(&t), Some("risk"));
    let e = as_coordinator(|| approve_with(&id, None, true, "raison")).err().expect("Jean's own").msg;
    assert!(e.contains("gave no verdict") && e.contains(&format!("herdr-projects approve {id}")), "{e}");
    let said = title(told(&id).iter().find(|e| e.contains(&format!("HERDR_PROJECTS_ID={id}"))).expect("told"));
    assert!(said.contains("Jean approuve"), "{said}");
}
#[test]
fn a_negative_risk_review_with_no_point_asked_once_more_is_judged_on_its_second_verdict() {
    let (_w, id) = waits(json!({ "review.rounds": 0 }), &[no_point(), demo_172()]);
    let t = task(&id);
    assert!(t.at("riskReview").s("error").is_empty() && t.at("riskReview").arr("findings").len() == 1, "{}", t.at("riskReview"));
    assert!(t.s("msg").contains("Aucun point réservé à Jean"), "{}", t.s("msg"));
    as_coordinator(|| approve_with(&id, None, true, "Migration sûre.")).unwrap();
}
#[test]
fn a_negative_risk_review_kept_with_no_point_blocks_the_coordinator_as_a_point_with_no_category() {
    let (_w, id) = waits(json!({ "review.rounds": 0 }), &[demo_172()]);
    // A verdict kept before the board refused one with no point: its text alone says what is wrong.
    let mut v = task(&id).at("riskReview").clone();
    v["findings"] = json!([]);
    v["text"] = json!("Le script de reprise supprime des lignes en production.");
    sw::store::tasks::set(&id, json!({ "riskReview": v })).unwrap();
    let t = task(&id);
    assert_eq!(sw::coordinator::jeans_own::why(&t), Some("risk"));
    let e = as_coordinator(|| approve_with(&id, None, true, "raison")).err().expect("Jean's own").msg;
    assert!(e.contains("only Jean lets pass") && e.contains("supprime des lignes en production"), "{e}");
    assert!(sw::finish::risk_review::said(&t).contains("Point pour Jean (point non classé)"), "{}", sw::finish::risk_review::said(&t));
    assert!(read(&json!({ "commit": "abc1234def", "meets": false, "text": "Non.", "findings": [] }).to_string(), "abc1234def").is_err(), "refused when read");
}
