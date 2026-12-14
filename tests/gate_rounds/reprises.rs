//! A family of faults that keeps coming back, a new form each round: from its second reprise the agent is told to change
//! the structure, with every form seen so far; from its third the board sends nothing back by itself and the task stops
//! for a reduced scope or a question, a coordinator's restart included.
use super::{finding, pane_prompts, settled, verdict, work};
use crate::common;
use common::*;
use serde_json::{json, Value};
use sw::gate as g;
use sw::json::*;
use sw::store::reviews::review_history;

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
const STRUCTURE: &str = "Change the structure instead of adding one more case";

#[test]
fn the_real_loop_f20_at_its_sixth_reprise_is_never_sent_back_without_the_change_of_structure_and_its_forms() {
    let h = replay();
    let f20 = h[7].arr("findings").iter().find(|f| f.s("id") == "F20").unwrap().clone();
    assert_eq!((f20.s("repete"), f20.i("reprises")), ("F13", 6), "the board counted it so");
    // every round, every finding that comes back for the second time or more: the words that change the method
    for (r, rv) in h.iter().enumerate() {
        let msg = g::review_message(rv, false);
        for f in g::split(rv, None).required.iter().filter(|f| f.i("reprises") >= 2) {
            assert!(msg.contains(STRUCTURE) && msg.contains("normalize the input once") && msg.contains("closed list") && msg.contains("reduce the scope"), "round {}: {} sent without the change of structure:\n{msg}", r + 1, f.s("id"));
        }
    }
    // F20: every form of its family seen before, in the order they came (F13 ← F4 ← F6 ← F9 ← F12 ← F14)
    let msg = g::review_message(&h[7], false);
    let seen = [(1, "F4"), (2, "F4"), (2, "F6"), (3, "F4"), (3, "F6"), (4, "F9"), (5, "F12"), (6, "F13"), (6, "F14")];
    let at: Vec<usize> = seen.iter().map(|(r, id)| msg.find(&form(*r, id)).unwrap_or_else(|| panic!("{} missing:\n{msg}", form(*r, id)))).collect();
    assert!(at.windows(2).all(|w| w[0] < w[1]), "{at:?}");
}

fn back(repete: &str, subject: &str) -> Value { verdict(vec![finding("major", subject, if repete.is_empty() { json!({}) } else { json!({ "repete": repete }) })], json!({})) }
fn motif(t: &Obj) -> (String, String) { (t.at("blocked").t("motif"), t.at("blocked").t("msg")) }

#[test]
fn a_family_back_a_third_time_stops_the_task_and_a_coordinators_restart_stops_again_at_the_next_reprise() {
    let w = world_with(Opts { repo: true, origin: true, settings: json!({ "review.rounds": 9, "review.total": 20 }), ..Default::default() });
    w.script(json!({ "worker": (1..=4).map(work).collect::<Vec<_>>(), "reviewer": [back("", "first form"), back("F1", "second form"), back("F2", "third form"), back("F3", "fourth form")] }));
    let id = w.add("A loop");
    delegate(&id);
    let t = settled(&id, "approval");
    let p = pane_prompts(&w, &t);
    assert_eq!((t.s("stage"), review_history(&t).len(), p.len()), ("approval", 4, 4), "{}", t.s("msg"));
    assert!(p[2].contains("property test of the whole family") && !p[2].contains(g::STRUCTURE), "{}", p[2]);
    assert!(p[3].contains(g::STRUCTURE) && p[3].contains("Forms already seen:\n  - F1: first form\n  - F2: second form"), "{}", p[3]);
    // the fourth form: nothing goes back by itself; the task waits, for a reduced scope or a question
    let (m, why) = motif(&t);
    assert_eq!(m, "limite-revue");
    assert!(why.contains("the fault of F4 came back 3 times") && why.contains("reduced scope, or ask a question") && t.s("msg").starts_with(&why), "{why} / {}", t.s("msg"));
    assert_eq!(sw::notify::event_of(&t), "needs you");
    // a coordinator's restart under `approve.coordinator yes`: sent with the change of structure; the next form stops again
    common::pilot::ok(&["set", "approve.coordinator", "yes"]);
    w.script(json!({ "worker": [work(5), work(6)], "reviewer": [back("F4", "fifth form"), back("F5", "sixth form")] }));
    { let _co = sw::who_speaks::from_afar("coordinator"); sw::actions::finish_line::retry(&id).unwrap(); }
    let t = settled(&id, "approval");
    let p = pane_prompts(&w, &t);
    assert_eq!((review_history(&t).len(), p.len()), (5, 5), "{}", t.s("msg"));
    assert!(p[4].contains(g::STRUCTURE) && p[4].contains("- F3: third form"), "{}", p[4]);
    assert!(motif(&t).1.contains("the fault of F5 came back 4 times"), "{:?}", motif(&t));
}

#[test]
fn below_the_third_reprise_or_below_the_gate_the_work_still_goes_back_by_itself() {
    let w = world_with(Opts { repo: true, origin: true, settings: json!({ "review.rounds": 9, "review.total": 20 }), ..Default::default() });
    let minor = verdict(vec![finding("minor", "a minor form", json!({ "repete": "F3" })), finding("critical", "another fault", json!({}))], json!({}));
    w.script(json!({ "worker": (1..=5).map(work).collect::<Vec<_>>(), "reviewer": [back("", "first form"), back("F1", "second form"), back("F2", "third form"), minor, verdict(vec![], json!({}))] }));
    let id = w.add("Not a loop yet");
    delegate(&id);
    let t = settled(&id, "approval");
    assert_eq!((review_history(&t).len(), pane_prompts(&w, &t).len(), motif(&t).0.as_str()), (5, 5, ""), "{}", t.s("msg"));
    assert!(t.at("review").at("pass") == &json!(true));
}
