//! A finding nobody proved by running something is set aside: it sends nothing back, counts as no round, and the pull
//! request names it. A proven one goes back as before.
use super::{settled, work};
use crate::common;
use common::*;
use serde_json::{json, Value};
use sw::finish::review_brief::parse_verdict;
use sw::gate as g;
use sw::json::*;

fn proven() -> Value { json!({ "ran": "cat f.txt", "saw": "1, the task asked for 2" }) }
fn major(proof: Value) -> Value { json!({ "severity": "major", "subject": "f.txt holds the wrong number", "where": "f.txt", "proof": proof }) }
fn verdict(meets: bool, findings: Vec<Value>) -> Value { json!({ "verdict": { "meets": meets, "text": "Looked at it.", "findings": findings } }) }

fn read(meets: bool, findings: Vec<Value>, earlier: Option<&[Value]>) -> (bool, Vec<String>, Vec<String>) {
    let mut rv = parse_verdict(&json!({ "meets": meets, "text": "T.", "findings": findings }).to_string(), "", earlier, &["F1".into()]).unwrap().unwrap();
    g::stamp(&mut rv, "major");
    let names = |k: &str| rv.arr(k).iter().map(|f| f.t("subject")).collect::<Vec<_>>();
    (rv.b("pass"), names("findings"), names("discarded"))
}

#[test]
fn only_a_really_empty_proof_is_set_aside_and_a_malformed_one_blocks() {
    for (proof, blocks, shown) in [
        (proven(), true, "cat f.txt → 1, the task asked for 2"),
        (json!({ "ran": "opened the page and pressed Save", "saw": "nothing was saved" }), true, "opened the page and pressed Save → nothing was saved"),
        (json!({ "ran": "npm test", "saw": 1 }), true, "npm test → 1"),
        (json!("ran npm test: it fails"), true, "ran npm test: it fails"),
        (json!({ "ran": "npm test", "saw": " " }), true, "npm test"),
        (json!({ "ran": "npm test" }), true, "npm test"),
        (json!({ "ran": "", "saw": "it fails" }), true, "it fails"),
        (json!({ "ran": "npm test", "saw": "1 failed", "note": "twice" }), true, r#"{"ran":"npm test","saw":"1 failed","note":"twice"}"#),
        (json!({ "ran": "", "saw": "", "note": "I read f.txt" }), true, r#"{"ran":"","saw":"","note":"I read f.txt"}"#),
        (json!({ "command": "npm test" }), true, r#"{"command":"npm test"}"#),
        (json!({ "ran": { "pending": true }, "saw": [null] }), true, r#"{"ran":{"pending":true},"saw":[null]}"#),
        (json!({ "ran": 0, "saw": 1 }), true, "0 → 1"),
        (json!(["npm test", "1 failed"]), true, r#"["npm test","1 failed"]"#),
        (json!(0), true, "0"),
        (json!(false), true, "false"),
        (json!("?"), true, "?"),
        (json!(""), false, ""), (json!(" \n"), false, ""), (Value::Null, false, ""), (json!({}), false, ""), (json!([]), false, ""),
        (json!({ "ran": "", "saw": null }), false, ""), (json!({ "ran": [" "], "saw": {} }), false, ""),
    ] {
        let f = major(proof.clone());
        assert_eq!(read(true, vec![f.clone()], None).0, !blocks, "{proof}");
        let (counts, aside) = g::set_aside(&json!([f]), None);
        assert_eq!((counts.len(), aside.len()), if blocks { (1, 0) } else { (0, 1) }, "{proof}");
        assert_eq!(counts.iter().chain(&aside).next().unwrap().s("proof").len() > 0, blocks, "{proof}");
        if !shown.is_empty() { assert_eq!(counts[0].s("proof"), shown); }
    }
    // no `proof` at all is empty; the two parts written on the finding itself are not
    let mut none = major(json!("")); none.as_object_mut().unwrap().remove("proof");
    assert!(read(true, vec![none], None).0);
    let mut beside = major(json!("")); beside["ran"] = json!("cat f.txt"); beside["saw"] = json!("1");
    assert!(!read(true, vec![beside.clone()], None).0);
    assert_eq!(g::set_aside(&json!([beside]), None).0[0].s("proof"), "cat f.txt → 1");
    // a note about a fault from before never blocks: it stays a note
    let mut old = major(json!("")); old["preexisting"] = json!(true);
    assert_eq!(read(false, vec![old], None), (true, vec!["f.txt holds the wrong number".to_string()], vec![]));
}

#[test]
fn an_answer_of_no_never_passes_because_findings_are_set_aside() {
    const NO: &str = "The change does not do what the task asked.";
    let (pass, found, aside) = read(false, vec![major(json!(""))], None);
    assert_eq!((pass, found, aside.len()), (false, vec![NO.to_string()], 1));
    // also beside a smaller finding that counts and would pass by itself
    let mut nit = major(json!("read it")); nit["severity"] = json!("minor"); nit["subject"] = json!("A nit");
    let (pass, found, aside) = read(false, vec![nit.clone(), major(json!(""))], None);
    assert_eq!((pass, found, aside.len()), (false, vec!["A nit".to_string(), NO.into()], 1));
    // not where it passes without them too, nor beside one that already blocks
    let mut empty_nit = nit.clone(); empty_nit["proof"] = json!("");
    assert!(read(false, vec![nit, empty_nit], None).0);
    assert_eq!(read(false, vec![major(json!("read it")), major(json!(""))], None).1.len(), 1);
}

#[test]
fn a_major_finding_without_proof_sends_nothing_back_and_the_pull_request_names_it_set_aside() {
    let w = world_with(Opts { repo: true, origin: true, ..Default::default() });
    // a second round is there to be had: none is asked for
    w.script(json!({ "worker": [work(1), work(2)], "reviewer": [verdict(true, vec![major(json!(""))]), verdict(true, vec![])] }));
    let id = w.add("A claim");
    delegate(&id);
    let t = settled(&id, "approval");
    assert_eq!(t.s("stage"), "approval", "{}", t.at("failure"));
    assert_eq!((t.i("reviewRounds"), sw::finish::rounds::spent(&t), prompts(&w, t.at("link").s("pane")).len()), (0, 0, 1), "nothing went back");
    assert_eq!((t.at("review").at("pass"), g::result(t.at("review"), "")), (&json!(true), "Pass".to_string()));
    let log = gh_log(&w);
    assert!(log.contains("**Écarté, non prouvé**\n- **major**: f.txt holds the wrong number (`f.txt`)"), "{log}");
    assert!(!log.contains("No findings."), "{log}");
}

#[test]
fn free_text_and_an_answer_of_no_go_back() {
    for v in [verdict(true, vec![major(json!("I read f.txt"))]), verdict(false, vec![major(json!(""))])] {
        let w = world_with(Opts { repo: true, origin: true, ..Default::default() });
        w.script(json!({ "worker": [work(1), work(2)], "reviewer": [v, verdict(true, vec![])] }));
        let id = w.add("Goes back");
        delegate(&id);
        let t = settled(&id, "approval");
        assert_eq!((t.i("reviewRounds"), sw::finish::rounds::spent(&t), prompts(&w, t.at("link").s("pane")).len()), (1, 1, 2));
    }
}

#[test]
fn a_proven_finding_goes_back_as_before_also_beside_one_set_aside() {
    let w = world_with(Opts { repo: true, origin: true, ..Default::default() });
    let mut claim = major(json!(""));
    claim["severity"] = json!("critical"); claim["subject"] = json!("It might lose data");
    w.script(json!({ "worker": [work(1), work(2)], "reviewer": [verdict(true, vec![major(proven()), claim]), verdict(true, vec![])] }));
    let id = w.add("A proven fault");
    delegate(&id);
    let t = settled(&id, "approval");
    assert_eq!(t.s("stage"), "approval", "{}", t.at("failure"));
    let p = prompts(&w, t.at("link").s("pane"));
    assert_eq!((t.i("reviewRounds"), sw::finish::rounds::spent(&t), p.len()), (1, 1, 2));
    assert!(p[1].contains("[major] f.txt holds the wrong number (f.txt)\n  Proof: cat f.txt → 1, the task asked for 2") && !p[1].contains("It might lose data"), "{}", p[1]);
    assert!(gh_log(&w).contains("**Écarté, non prouvé**\n- **critical**: It might lose data"), "{}", gh_log(&w));
}

#[test]
fn an_open_finding_that_comes_back_in_free_text_still_blocks_and_with_an_empty_proof_is_set_aside() {
    let earlier = vec![json!({ "id": "F1", "severity": "major", "subject": "Wrong number", "where": "f.txt", "proof": "cat f.txt → 1" })];
    let back = |meets: bool, proof: Value| { let mut f = major(proof); f["id"] = json!("F1"); read(meets, vec![f], Some(&earlier)).0 };
    assert_eq!((back(true, json!("still 1")), back(true, proven()), back(true, json!("")), back(false, json!(""))), (false, false, true, false));
}

#[test]
fn an_earlier_findings_own_status_decides_whether_an_empty_proof_sets_it_aside() {
    let back = |was: bool, says: bool, meets: bool| {
        let earlier = vec![json!({ "id": "F1", "severity": "major", "subject": "Wrong number", "where": "f.txt", "proof": "cat f.txt → 1", "preexisting": was })];
        let mut f = major(json!("")); f["id"] = json!("F1"); f["preexisting"] = json!(says);
        let (pass, found, aside) = read(meets, vec![f], Some(&earlier));
        (pass, found.len(), aside.len())
    };
    // the task's own finding: set aside, whatever the new verdict calls it
    for says in [true, false] { assert_eq!(back(false, says, true), (true, 0, 1)); }
    assert!(!back(false, true, false).0);
    // a fault from before: a note, whatever the new verdict calls it
    for (says, meets) in [(true, true), (false, true), (true, false), (false, false)] { assert_eq!(back(true, says, meets), (true, 1, 0)); }
}
