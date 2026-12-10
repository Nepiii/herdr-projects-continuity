//! A fault that comes back, marked `repete` by the reviewer, changes the method: a property test is asked
//! for the first time its family comes back.
use super::{pane_prompts, settled, verdict, work};
use crate::common;
use common::*;
use serde_json::{json, Value};
use sw::finish::review_brief::parse_verdict;
use sw::gate as g;
use sw::json::*;
use sw::store::reviews::{review_history, review_round};

const FAMILY: &str = "une régule de 599 € couvre deux demandes";
const FILES: [&str; 5] = ["regules-attendues.mjs", "itm-projection.mjs", "regulations.mjs", "regules-imprimees.mjs", "historical-decisions.mjs"];

/// Five findings of the family, one per file; `repete`: the earlier finding each takes up.
fn five(repete: &str) -> Value {
    verdict(FILES.iter().map(|f| { let mut v = json!({ "severity": "major", "subject": format!("{FAMILY} ({f})"), "where": f, "proof": { "ran": "ran it", "saw": "it is wrong" } }); if !repete.is_empty() { v["repete"] = json!(repete); } v }).collect(), json!({}))
}
fn reviewer_briefs(w: &World) -> Vec<String> { w.state().arr("briefs").iter().map(text).collect() }
fn counts(t: &Obj) -> (i64, i64, i64) { (review_round(t), t.i("reviewRounds"), sw::finish::rounds::spent(t)) }

/// The 15 findings of TCK-2053 (F1 to F15, one family through 5 files), five a round.
#[test]
fn tck_2053_a_family_that_comes_back_asks_a_property_test_the_first_time() {
    let w = world_with(Opts { repo: true, origin: true, ..Default::default() });
    w.script(json!({ "worker": (1..=6).map(work).collect::<Vec<_>>(), "reviewer": [five(""), five("F1"), five("F6"), verdict(vec![], json!({}))] }));
    let id = w.add("TCK-2053");
    delegate(&id);
    let t = settled(&id, "approval");
    let p = pane_prompts(&w, &t);
    assert_eq!((t.s("stage"), counts(&t), p.len()), ("approval", (4, 3, 3), 4), "{}", t.at("failure"));
    assert_eq!(p.iter().map(|p| p.contains("property test of the whole family that fails on the fault")).collect::<Vec<_>>(), [false, false, true, false]);
    let ids: Vec<String> = review_history(&t).iter().flat_map(|e| e.arr("findings").iter().map(|f| f.t("id")).collect::<Vec<_>>()).collect();
    assert_eq!(ids, (1..=15).map(|n| format!("F{n}")).collect::<Vec<_>>());
    let marks: Vec<Vec<String>> = review_history(&t).iter().map(|e| e.arr("findings").iter().map(|f| f.t("repete")).collect()).collect();
    assert_eq!((marks[0][0].as_str(), marks[1][4].as_str(), marks[2][4].as_str()), ("", "F1", "F6"), "the history keeps the mark");
}

fn known(ids: &[&str]) -> Vec<String> { ids.iter().map(|s| s.to_string()).collect() }

#[test]
fn a_mark_that_names_no_earlier_finding_is_refused_in_every_shape() {
    for (mark, ok) in [(json!("F1"), true), (json!(" F2 "), true), (json!(null), false), (json!(""), false), (json!(" "), false), (json!("\u{a0}"), false),
        (json!("F99"), false), (json!("f1"), false), (json!("F1, F2"), false), (json!(1), false), (json!(["F1"]), false), (json!({ "id": "F1" }), false), (json!(true), false), (json!({}), false), (json!([]), false)] {
        let mut v = five("")["verdict"].clone(); v["findings"][2]["repete"] = mark.clone();
        let r = parse_verdict(&v.to_string(), "", None, &known(&["F1", "F2"]));
        assert_eq!(r.is_ok(), ok, "{mark}");
        if let Err(e) = r { assert!(e.msg.contains("names no finding of an earlier round of this task (F1, F2)"), "{}", e.msg); }
    }
    // not one of the same verdict either, nor on a first review
    let mut v = five("")["verdict"].clone(); v["findings"][0]["id"] = json!("F1"); v["findings"][1]["repete"] = json!("F1");
    assert!(parse_verdict(&v.to_string(), "", None, &[]).unwrap_err().msg.contains("there is none"));
}

#[test]
fn a_refused_verdict_is_reviewed_again_by_one_told_why_and_a_second_refusal_fails_the_review() {
    for again in [true, false] {
        let w = world();
        w.script(json!({ "worker": [work(1), work(2)], "reviewer": [five(""), five("F99"), if again { five("F1") } else { five("F99") }, verdict(vec![], json!({}))] }));
        let id = w.add("F99");
        delegate(&id);
        let t = settled(&id, if again { "approval" } else { "failed" });
        let told: Vec<String> = reviewer_briefs(&w).into_iter().filter(|p| p.contains("The verdict of this review was refused, and it starts over: repete F99 names no finding of an earlier round of this task (F1, F2, F3, F4, F5).")).collect();
        assert_eq!(told.len(), 1, "{:?}", reviewer_briefs(&w).len());
        assert_eq!((t.s("stage"), counts(&t)), if again { ("approval", (3, 2, 2)) } else { ("failed", (2, 1, 1)) }, "{}", t.at("failure"));
        if !again { assert!(t.at("failure").s("detail").contains("F99 names no finding"), "{}", t.at("failure")); }
    }
}

#[test]
fn a_family_is_a_chain_counted_once_a_round_and_only_where_it_holds_the_work_back() {
    let rv = |fs: Vec<Value>| { let mut r = obj(json!({ "meets": true, "findings": fs, "text": "T." })); g::stamp(&mut r, "major"); r };
    let f = |id: &str, sev: &str, rep: &str| { let mut v = json!({ "id": id, "severity": sev, "subject": id, "where": "", "proof": "p", "preexisting": false }); if !rep.is_empty() { v["repete"] = json!(rep); } v };
    let count = |rounds: Vec<Vec<Value>>| { let mut h: Vec<Value> = vec![]; for r in rounds { let mut r = rv(r); g::count_reprises(&mut r, &h); h.push(Value::Object(r)); } let last: Vec<i64> = h.last().unwrap().arr("findings").iter().map(|f| f.i("reprises")).collect(); last };
    let a = || vec![f("F1", "major", ""), f("F2", "major", "")];
    assert_eq!(count(vec![a()]), vec![0, 0]);
    // several of one family in one round are one; two families are counted apart
    assert_eq!(count(vec![a(), vec![f("F3", "major", "F1"), f("F4", "major", "F1"), f("F5", "major", "F2")]]), vec![1, 1, 1]);
    assert_eq!(count(vec![a(), vec![f("F3", "major", "F1")], vec![f("F4", "major", "F2")]]), vec![1]);
    // through the chain, its first finding again, the same finding under its own id, two branches
    for last in [f("F4", "major", "F3"), f("F4", "major", "F1"), f("F1", "major", "F1"), f("F3", "critical", "F1")] { assert_eq!(count(vec![a(), vec![f("F3", "major", "F1")], vec![last]]), vec![2]); }
    // below the gate, or there before: no reprise, but a link of the chain
    let mut old = f("F4", "major", "F1"); old["preexisting"] = json!(true);
    for mild in [f("F4", "minor", "F1"), old] { assert_eq!(count(vec![a(), vec![f("F3", "major", "F1")], vec![mild.clone()]]), vec![0]); assert_eq!(count(vec![a(), vec![mild], vec![f("F5", "major", "F4")]]), vec![1]); }
}

#[test]
fn the_brief_gives_the_shape_the_rule_and_every_earlier_finding() {
    let w = world_with(Opts { repo: true, origin: true, ..Default::default() });
    w.script(json!({ "worker": (1..=6).map(work).collect::<Vec<_>>(), "reviewer": [five(""), five("F1"), five("F6"), verdict(vec![], json!({}))] }));
    let id = w.add("Brief");
    delegate(&id);
    settled(&id, "approval");
    let b = reviewer_briefs(&w);
    assert_eq!(b.len(), 4);
    assert!(!b[0].contains("repete"), "nothing to repeat on a first review");
    for (n, b) in b.iter().enumerate().skip(1) {
        assert!(b.contains(r#""preexisting": <true or false>, "repete": "<the id of the earlier finding it takes up"#) && b.contains("You judge the family by its cause, never by the file it is in."), "{b}");
        for f in 1..=n * 5 { assert!(b.contains(&format!("\n- F{f} [major] ")), "F{f} in brief {n}"); }
    }
}

#[test]
fn an_explicit_empty_repete_is_refused_when_it_names_no_earlier_finding() {
    for mark in [json!(null), json!(""), json!("  "), json!([])] {
        let w = world();
        let mut empty = five("F1"); empty["verdict"]["findings"][0]["repete"] = mark.clone();
        w.script(json!({ "worker": [work(1), work(2)], "reviewer": [five(""), empty.clone(), empty] }));
        let id = w.add("Empty mark");
        delegate(&id);
        let t = settled(&id, "failed");
        assert_eq!((t.s("stage"), counts(&t)), ("failed", (2, 1, 1)), "{mark}: {}", t.at("failure"));
        assert!(t.at("failure").s("detail").contains("names no finding of an earlier round"), "{}", t.at("failure"));
    }
    // left out, there is no mark
    assert!(parse_verdict(&five("")["verdict"].to_string(), "", None, &known(&["F1"])).is_ok());
}
