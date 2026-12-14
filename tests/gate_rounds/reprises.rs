//! A family of faults that keeps coming back, a new form each round: from its second reprise the agent is told to change
//! the structure, in every message that sends it back. Replayed on a real loop of ten rounds.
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
/// Each review as the board makes it: stamped at the default gate, its reprises counted on the ones before.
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

#[test]
fn the_real_loop_f20_at_its_sixth_reprise_is_never_sent_back_without_the_change_of_structure() {
    let h = replay();
    let f20 = h[7].arr("findings").iter().find(|f| f.s("id") == "F20").unwrap().clone();
    assert_eq!((f20.s("repete"), f20.i("reprises")), ("F13", 6), "the board counted it so");
    let msg = g::review_message(&h[7], false);
    assert!(msg.contains(&format!("- {} (repete F13)", form(7, "F20"))) && msg.contains(g::STRUCTURE), "F20 sent without the change of structure:\n{msg}");
    // every round, every finding that comes back for the second time or more: the words that change the method; the
    // first time, the property test only
    for rv in &h {
        let msg = g::review_message(rv, false);
        let s = g::split(rv, None);
        assert_eq!(msg.contains(g::STRUCTURE), s.required.iter().any(|f| f.i("reprises") >= 2), "{msg}");
        if s.required.iter().any(|f| f.i("reprises") >= 2) { assert!(msg.contains("normalize the input once") && msg.contains("closed list") && msg.contains("reduce the scope"), "{msg}"); }
    }
}

#[test]
fn an_old_review_sent_back_without_the_change_of_structure_is_still_the_boards_own() {
    let w = world();
    let id = w.add("Old hold");
    let finding = json!({ "id": "F3", "severity": "major", "subject": "A third form", "where": "f.txt", "proof": "read it", "repete": "F2", "reprises": 2 });
    let rv = json!({ "meets": false, "findings": [finding.clone()], "gate": "major", "pass": false, "text": "Not yet." });
    // what an older version sent: the same review, with no change of structure in it
    let mut old = rv.clone(); old["findings"][0].as_object_mut().unwrap().remove("reprises");
    let sent = g::review_message(&old, true);
    assert!(!sent.contains(g::STRUCTURE) && g::review_message(&rv, true).contains(g::STRUCTURE));
    let at = sw::clock::now() - 60000;
    let file = w.base.join("old.jsonl");
    let said = [format!("Work board task {id}, role: agent.\n\nDo it."), sent];
    let lines: Vec<String> = said.iter().enumerate().map(|(i, text)| json!({ "type": "user", "timestamp": sw::clock::iso(at + i as i64 * 20000), "message": { "role": "user", "content": if i > 0 { json!([{ "type": "text", "text": text }]) } else { json!(format!("\n\n<pasted_content id=\"ab12\">\n{text}\n</pasted_content id=\"ab12\">")) } } }).to_string()).collect();
    std::fs::write(&file, lines.join("\n") + "\n").unwrap();
    sw::store::tasks::update(&id, |t| {
        t.put("stage", "approval"); t.put("requireApproval", true); t.put("agent", "claude"); t.put("transcript", json!(file.display().to_string()));
        let mut e = rv.clone(); e["round"] = json!(1); e["at"] = json!(at + 10000); t.put("reviews", json!([e]));
        Ok(sw::store::tasks::Change::Write)
    }).unwrap();
    assert!(sw::finish::old_holds::never_stepped_into(&task(&id)), "the old send-back is the board's own words");
}
