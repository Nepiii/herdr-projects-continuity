//! The restart of a family's stop: only one who may approve it lifts it, the first note wins, and the stop stays on
//! until the note has reached the agent (a reopening meanwhile starts nothing; a note not delivered leaves the task as
//! it was); two forms alike at both ends each show where their proofs differ.
use super::reprises::back;
use super::reprises_restart::{last_prompt, stopped, world_of};
use super::{pane_prompts, settled, work};
use crate::common;
use common::*;
use serde_json::{json, Value};
use sw::actions::finish_line as fl;
use sw::json::*;

#[test]
fn reopening_a_familys_stop_from_another_machine_does_not_start_its_exited_agent() {
    let w = world_of(json!({ "review.rounds": 9, "review.total": 20, "approve.coordinator": "yes" }));
    let id = stopped(&w);
    w.patch(|s| { for p in s["panes"].as_array_mut().unwrap() { p["agent"] = Value::Null; } }); // its agent has exited, its conversation kept
    let kept = sw::agents::homes::claude_home().join("projects").join("kept").join(format!("{}.jsonl", task(&id).s("session")));
    std::fs::create_dir_all(kept.parent().unwrap()).unwrap(); std::fs::write(&kept, "{}\n").unwrap();
    assert!(sw::delegate::launch::resumable(&task(&id)) && !sw::store::files::marker_alive(task(&id).at("runner")), "{}", task(&id).at("session"));
    let _co = sw::who_speaks::from_afar("coordinator");
    let a = sw::remote::door("do", &json!({ "action": "reopen", "id": id })).unwrap();
    assert!(!a.b("hasAgent"), "{a}");
    assert!(w.state().arr("panes").iter().all(|p| p.at("agent").is_null()), "no agent was started");
    assert!(task(&id).b("familyStop"));
}

#[test]
fn only_one_who_may_approve_lifts_the_stop_whatever_the_tasks_stage() {
    let w = world_of(json!({ "review.rounds": 9, "review.total": 20 }));
    let id = stopped(&w);
    let n = pane_prompts(&w, &task(&id)).len();
    let as_co = || { let _co = sw::who_speaks::from_afar("coordinator"); fl::send_error_noted(&id, "Reduced scope: the first form only.") };
    assert!(as_co().is_err());
    sw::actions::talk::stop(&id).unwrap(); // stopped by hand: no longer at the review limit's stage
    let r = as_co();
    assert!(r.as_ref().is_err_and(|e| e.msg.contains("only one who may approve")), "{:?}", r.map(|s| s.msg));
    assert_eq!((task(&id).b("familyStop"), pane_prompts(&w, &task(&id)).len()), (true, n));
}

#[test]
fn of_two_restarts_of_the_same_stop_the_first_note_wins_and_the_second_is_refused() {
    let w = world_of(json!({ "review.rounds": 9, "review.total": 20 }));
    let id = stopped(&w);
    let n = pane_prompts(&w, &task(&id)).len();
    w.script(json!({ "worker": [work(7), work(8)], "reviewer": [back("", "unrelated"), back("", "unrelated")] }));
    let (a, b) = (task(&id), task(&id)); // both read before either writes
    sw::finish::review_limit::retry(&a, "Keep Markdown only.").unwrap();
    let second = sw::finish::review_limit::retry(&b, "Keep HTML only.");
    assert!(second.as_ref().is_err_and(|e| e.msg.contains("already lifted")), "{:?}", second.map(|s| s.map(|s| s.msg)));
    let p = pane_prompts(&w, &task(&id));
    assert_eq!(p.len(), n + 1);
    assert!(p.last().unwrap().ends_with("Keep Markdown only."));
}

#[test]
fn a_reopening_while_a_restart_is_under_way_starts_nothing_until_its_note_is_delivered() {
    let w = world_of(json!({ "review.rounds": 9, "review.total": 20 }));
    let id = stopped(&w);
    w.patch(|s| { for p in s["panes"].as_array_mut().unwrap() { p["agent"] = Value::Null; } }); // its agent has exited, its conversation kept
    let kept = sw::agents::homes::claude_home().join("projects").join("kept").join(format!("{}.jsonl", task(&id).s("session")));
    std::fs::create_dir_all(kept.parent().unwrap()).unwrap(); std::fs::write(&kept, "{}\n").unwrap();
    // another machine opens it while the restart's note is on its way, and that note never arrives
    let r: Result<(), _> = sw::finish::family_stop::lift(&id, "Reduced scope: the first form only.", || {
        let a = sw::finish::family_stop::elsewhere(|| sw::remote::door("do", &json!({ "action": "reopen", "id": id })).unwrap());
        assert!(!a.b("hasAgent"), "{a}");
        Err(sw::err::Error::new("the connection to herdr was lost"))
    });
    assert!(r.is_err());
    let t = task(&id);
    assert!(w.state().arr("panes").iter().all(|p| p.at("agent").is_null()), "no agent was started");
    assert!(t.b("familyStop") && !t.at("familyStop").b("lifting"), "{}", t.at("familyStop"));
}

#[test]
fn a_note_that_does_not_reach_the_agent_leaves_the_stop_on_the_task_as_it_was_and_the_same_restart_can_be_made_again() {
    let w = world_of(json!({ "review.rounds": 9, "review.total": 20 }));
    let id = stopped(&w);
    let (before, n) = (task(&id), pane_prompts(&w, &task(&id)).len());
    w.patch(|s| s["promptFails"] = json!(true));
    assert!(fl::send_error_noted(&id, "Reduced scope: the first form only.").is_err());
    let t = task(&id);
    assert_eq!((t.s("stage"), t.s("msg"), t.b("familyStop"), t.at("familyStop").b("lifting")), ("approval", before.s("msg"), true, false));
    assert_eq!(pane_prompts(&w, &t).len(), n);
    for k in ["stage", "msg", "review", "reviewRounds", "blocked"] { assert_eq!(t.at(k), before.at(k), "{k}"); }
    // herdr is back: the same restart goes, and the stop with it
    w.patch(|s| s["promptFails"] = json!(false));
    w.script(json!({ "worker": [work(9)], "reviewer": [back("", "unrelated")] }));
    fl::send_error_noted(&id, "Reduced scope: the first form only.").unwrap();
    let t = task(&id);
    assert!(!t.b("familyStop") && last_prompt(&w, &id).ends_with("Reduced scope: the first form only."));
}

#[test]
fn two_forms_alike_at_both_ends_each_show_where_their_proofs_differ() {
    let w = world_of(json!({ "review.rounds": 0 }));
    let (start, end) = ("ran the parser on a FAX whose department is written around the store code, ".repeat(10), " and the claim came out at 54 euros".repeat(12));
    let same = |mid: &str, rep: bool| { let mut v = back(if rep { "F1" } else { "" }, "the store code is lost"); v["verdict"]["findings"][0]["proof"] = json!(format!("{start}{mid}{end}")); if rep { v["verdict"]["findings"][0]["id"] = json!("F1"); } v };
    w.script(json!({ "worker": (1..=4).map(work).collect::<Vec<_>>(), "reviewer": [same("MARKDOWN-LINK", false), same("HTML-TAG", true), same("BOLD", true)] }));
    let id = w.add("Middle");
    delegate(&id);
    for _ in 0..2 { settled(&id, "approval"); fl::send_review(&id).unwrap(); }
    settled(&id, "approval");
    fl::send_review(&id).unwrap();
    let p = last_prompt(&w, &id);
    let forms: Vec<&str> = p.lines().filter(|l| l.starts_with("  - F1: ")).collect();
    assert_eq!(forms.len(), 2, "{p}");
    assert!(forms[0] != forms[1] && forms[0].contains("MARKDOWN-LINK") && forms[1].contains("HTML-TAG"), "{forms:#?}");
}
