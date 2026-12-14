//! A family of faults that keeps coming back, a new form each round: from its second reprise the agent is told to change
//! the structure, with every form seen so far, in every message that sends it back.
use super::{finding, settled, verdict, work};
use crate::common;
use common::*;
use serde_json::{json, Value};
use sw::gate as g;
use sw::json::*;

/// The rounds of a real loop (ten reviews of one task, 28 findings): each finding's id, severity and `repete`, as the
/// board kept them. Its subjects are not kept here; each is made from its round and its id.
const LOOP: [&[(&str, &str, &str)]; 10] = [
    &[("F1", "critical", ""), ("F2", "critical", "")],
    &[("F1", "critical", "F1"), ("F4", "critical", ""), ("F5", "critical", "")],
    &[("F1", "critical", "F1"), ("F4", "critical", "F4"), ("F6", "critical", "F4")],
    &[("F1", "critical", "F1"), ("F4", "critical", "F4"), ("F6", "critical", "F6")],
    &[("F7", "critical", "F1"), ("F8", "critical", ""), ("F9", "critical", "F6")],
    &[("F10", "critical", "F7"), ("F11", "critical", "F8"), ("F12", "critical", "F9")],
    &[("F13", "critical", "F4"), ("F14", "critical", "F12"), ("F15", "critical", "F7"), ("F16", "critical", "F1"), ("F17", "critical", ""), ("F18", "major", ""), ("F19", "minor", "")],
    &[("F20", "critical", "F13"), ("F21", "critical", "F14"), ("F22", "critical", "F1"), ("F23", "critical", ""), ("F19", "minor", "F19")],
    &[("F25", "critical", "F11"), ("F26", "critical", "F20"), ("F19", "minor", "F19")],
    &[("F27", "critical", "F25"), ("F28", "critical", "F26"), ("F19", "minor", "F19")],
];
fn form(round: usize, id: &str) -> String { format!("form {id} of round {}", round + 1) }
/// Each review as the board makes it: stamped at the default gate, its reprises counted on the ones before. It is sent
/// with the forms read from the whole history (`with_forms`).
fn replay() -> Vec<Value> {
    let mut h: Vec<Value> = vec![];
    for (r, list) in LOOP.iter().enumerate() {
        let fs: Vec<Value> = list.iter().map(|(id, sev, rep)| { let mut f = json!({ "id": id, "severity": sev, "subject": form(r, id), "where": "a.mjs", "proof": "ran it → wrong", "preexisting": false }); if !rep.is_empty() { f["repete"] = json!(rep); } f }).collect();
        let mut rv = obj(json!({ "meets": false, "text": "Looked at it.", "findings": fs }));
        g::stamp(&mut rv, "major");
        g::count_reprises(&mut rv, &h);
        h.push(Value::Object(rv));
    }
    h
}
const STRUCTURE: &str = "Change the structure instead of adding one more case";

#[test]
fn the_real_loop_f20_at_its_sixth_reprise_is_never_sent_back_without_the_change_of_structure_and_its_forms() {
    let h = replay();
    let f20 = h[7].arr("findings").iter().find(|f| f.s("id") == "F20").unwrap().clone();
    assert_eq!((f20.s("repete"), f20.i("reprises")), ("F13", 6), "the board counted it so");
    // F20: sent with the change of structure and every form of its family seen before, in the order they came
    // (F13 ← F4 ← F6 ← F9 ← F12 ← F14)
    let msg = g::review_message(&g::with_forms(&h[7], &h[..8]), false);
    assert!(msg.contains(&format!("- {} (repete F13, reprise 6)\n  Forms already seen:", form(7, "F20"))) && msg.contains(STRUCTURE), "F20 sent without the change of structure:\n{msg}");
    let seen = [(1, "F4"), (2, "F4"), (2, "F6"), (3, "F4"), (3, "F6"), (4, "F9"), (5, "F12"), (6, "F13"), (6, "F14")];
    let line = |r: usize, id: &str| format!("  - {}", json!({ "id": id, "kind": "text", "proof": "ran it → wrong", "ran": null, "saw": null, "subject": form(r, id) }));
    let at: Vec<usize> = seen.iter().map(|(r, id)| msg.find(&line(*r, id)).unwrap_or_else(|| panic!("{} missing:\n{msg}", form(*r, id)))).collect();
    assert!(at.windows(2).all(|w| w[0] < w[1]), "{at:?}");
    // every round, every finding that comes back for the second time or more: the words that change the method
    for (r, rv) in h.iter().enumerate() {
        let msg = g::review_message(&g::with_forms(rv, &h[..=r]), false);
        for f in g::split(rv, None).required.iter().filter(|f| f.i("reprises") >= 2) {
            assert!(msg.contains(STRUCTURE) && msg.contains("normalize the input once") && msg.contains("closed list") && msg.contains("reduce the scope"), "round {}: {} sent without the change of structure:\n{msg}", r + 1, f.s("id"));
            assert!(!msg.contains("Say in your pull request"), "the change of structure asks nothing beyond the task:\n{msg}");
        }
    }
}

/// The forms a message gives, each line one JSON object.
pub(super) fn forms_in(msg: &str) -> Vec<Value> {
    let lines: Vec<&str> = msg.split("Forms already seen:").skip(1).flat_map(|b| b.lines().skip(1).take_while(|l| l.starts_with("  - {"))).collect();
    let mut seen: Vec<&str> = vec![];
    for l in &lines { assert!(!seen.contains(l), "two forms read the same: {l}"); seen.push(l); }
    lines.iter().map(|l| serde_json::from_str(&l[4..]).unwrap_or_else(|e| panic!("{e}: {l}"))).collect()
}
pub(super) fn back(repete: &str, subject: &str) -> Value { verdict(vec![finding("major", subject, if repete.is_empty() { json!({}) } else { json!({ "repete": repete }) })], json!({})) }

/// Three reviews of one family, the third at its second reprise; then `rest`.
fn three(rest: Vec<Value>) -> Vec<Value> { [vec![back("", "first form"), back("F1", "second form"), back("F2", "third form")], rest].concat() }

#[test]
fn a_fallback_that_takes_over_at_a_second_reprise_is_told_to_change_the_structure() {
    let w = world_with(Opts { repo: true, origin: true, settings: json!({ "worker.fallback": "codex", "review.rounds": 2, "review.total": 20 }), ..Default::default() });
    for (k, v) in [("HERDR_PROJECTS_RETRY_MS", "30"), ("HERDR_PROJECTS_ENDED_MS", "0"), ("HERDR_PROJECTS_QUIET_MS", "60")] { unsafe { std::env::set_var(k, v) } }
    w.patch(|s| s["pids"] = json!(true));
    w.script(json!({ "worker": (1..=4).map(work).collect::<Vec<_>>(), "reviewer": three(vec![verdict(vec![], json!({}))]) }));
    let id = w.add("Taken over");
    delegate(&id);
    let t = settled(&id, "approval");
    let given = prompts(&w, t.at("link").s("pane"));
    let over = given.iter().find(|p| p.contains("You are taking this task over")).unwrap_or_else(|| panic!("{given:?}"));
    let subjects: Vec<String> = forms_in(over).iter().map(|f| f.t("subject")).collect();
    assert!(over.contains(g::STRUCTURE) && subjects == ["first form", "second form"], "{over}");
}
