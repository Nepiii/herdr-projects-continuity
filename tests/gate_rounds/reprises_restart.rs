//! A task stopped because a family of faults came back a third time: it stops in every mode, a restart is taken only
//! with a reduced scope or a question (a coordinator's too), a token budget reached never closes it, and the forms
//! the agent is given are read from the whole history of reviews, each subject whole.
use super::reprises::{back, motif};
use super::{pane_prompts, settled, work};
use crate::common;
use common::*;
use serde_json::{json, Value};
use sw::actions::finish_line as fl;
use sw::gate as g;
use sw::json::*;

const SCOPE: &str = "reduced scope or a question";
fn reviews(rest: Vec<Value>) -> Vec<Value> { [vec![back("", "first form"), back("F1", "second form"), back("F2", "third form")], rest].concat() }
fn world_of(settings: Value) -> World { world_with(Opts { repo: true, origin: true, settings, ..Default::default() }) }
/// The same where main is the human's own checkout, so that main moves by a commit there.
fn local_world(settings: Value) -> World { world_with(Opts { repo: true, settings, ..Default::default() }) }
/// Four reviews of one family, the fourth at its third reprise: the task stops there.
fn stopped(w: &World) -> String {
    w.script(json!({ "worker": (1..=5).map(work).collect::<Vec<_>>(), "reviewer": reviews(vec![back("F3", "fourth form")]) }));
    let id = w.add("A loop");
    delegate(&id);
    let t = settled(&id, "approval");
    assert_eq!(motif(&t).0, "limite-revue", "{}", t.s("msg"));
    id
}
fn last_prompt(w: &World, id: &str) -> String { pane_prompts(w, &task(id)).last().cloned().unwrap_or_default() }

#[test]
fn a_restart_without_a_reduced_scope_or_a_question_is_refused_for_the_human_and_for_a_coordinator() {
    let w = world_of(json!({ "review.rounds": 9, "review.total": 20 }));
    let id = stopped(&w);
    let before = task(&id);
    for said in [fl::retry(&id), fl::send_review(&id), fl::send_error_noted(&id, "  ")] { assert!(said.unwrap_err().msg.contains(SCOPE)); }
    common::pilot::ok(&["set", "approve.coordinator", "yes"]);
    { let _co = sw::who_speaks::from_afar("coordinator"); for said in [fl::retry(&id), fl::send_review(&id), fl::send_error_noted(&id, "")] { assert!(said.unwrap_err().msg.contains(SCOPE)); } }
    assert_eq!(task(&id), before, "nothing changed");
    // with a reduced scope: sent, the scope after the findings and the change of structure
    w.script(json!({ "worker": [work(6)], "reviewer": [back("", "unrelated")] }));
    { let _co = sw::who_speaks::from_afar("coordinator"); fl::send_error_noted(&id, "Reduced scope: only the first form; the rest is a new task.").unwrap(); }
    let p = last_prompt(&w, &id);
    assert!(p.contains(g::STRUCTURE) && p.contains("Reduced scope: only the first form"), "{p}");
}

#[test]
fn with_review_rounds_0_a_family_back_a_third_time_stops_the_task_too() {
    let w = world_of(json!({ "review.rounds": 0 }));
    w.script(json!({ "worker": (1..=5).map(work).collect::<Vec<_>>(), "reviewer": reviews(vec![back("F3", "fourth form")]) }));
    let id = w.add("By hand");
    delegate(&id);
    for _ in 0..3 { settled(&id, "approval"); fl::send_review(&id).unwrap(); }
    let t = settled(&id, "approval");
    assert_eq!(motif(&t).0, "limite-revue", "{}", t.s("msg"));
    assert!(motif(&t).1.starts_with("the fault of F4 came back 3 times"), "{:?}", motif(&t));
    { let _co = sw::who_speaks::from_afar("coordinator"); assert!(fl::send_review(&id).unwrap_err().msg.contains("only the human")); }
    assert!(fl::send_review(&id).unwrap_err().msg.contains(SCOPE));
    assert_eq!(task(&id).s("stage"), "approval");
}

#[test]
fn a_report_whose_family_comes_back_a_third_time_right_at_its_token_limit_is_never_closed() {
    let w = world_of(json!({ "review.rounds": 9, "review.total": 20, "review.when": "always", "reviewer.agent": "claude" }));
    let ends = |v: Value| { let mut v = v; v["ends"] = json!("claude-review-1510-made"); v };
    let note = |n: i64| json!({ "note": format!("Reported {n}.") });
    w.script(json!({ "worker": (1..=5).map(note).collect::<Vec<_>>(), "reviewer": reviews(vec![back("F3", "fourth form")]).into_iter().map(ends).collect::<Vec<_>>() }));
    let id = w.add("A report");
    delegate_with(&id, json!({ "limit.tokens": "6040" }));
    let t = settled(&id, "approval");
    assert_ne!(t.s("stage"), "done", "{}", t.s("msg"));
    assert_eq!(t.at("review").at("pass"), &json!(false));
    for said in [fl::retry(&id), sw::actions::limits::carry_on(&id, false)] { let _ = said; }
    assert_ne!(task(&id).s("stage"), "done", "{}", task(&id).s("msg"));
}

#[test]
fn reviews_saved_before_the_forms_existed_give_every_form_of_their_history() {
    let w = world_of(json!({ "review.rounds": 0 }));
    w.script(json!({ "worker": (1..=4).map(work).collect::<Vec<_>>(), "reviewer": reviews(vec![]) }));
    let id = w.add("Saved before");
    delegate(&id);
    for _ in 0..2 { settled(&id, "approval"); fl::send_review(&id).unwrap(); }
    settled(&id, "approval");
    // as an older version saved them: no forms anywhere
    let strip = |v: &mut Value| { for f in v["findings"].as_array_mut().into_iter().flatten() { if let Some(o) = f.as_object_mut() { o.remove("formes"); } } };
    sw::store::tasks::patch(&id, |t| { let mut rv = t.at("review").clone(); strip(&mut rv); t.put("review", rv); let mut h = t.arr("reviews").to_vec(); h.iter_mut().for_each(strip); t.put("reviews", h); }).unwrap();
    fl::send_review(&id).unwrap();
    let p = last_prompt(&w, &id);
    assert!(p.contains(g::STRUCTURE) && p.contains("Forms already seen:\n  - F1: first form (proof: ran it → it is wrong)\n  - F2: second form (proof: ran it → it is wrong)"), "{p}");
}

#[test]
fn each_form_is_given_whole_however_long_its_common_start() {
    let w = world_of(json!({ "review.rounds": 9, "review.total": 20 }));
    let long = "a store code hidden by formatting around the department, ".repeat(5);
    w.script(json!({ "worker": (1..=4).map(work).collect::<Vec<_>>(), "reviewer": [back("", &format!("{long}as a Markdown link")), back("F1", &format!("{long}as an HTML tag")), back("F2", "third form"), back("", "")] }));
    let id = w.add("Long subjects");
    delegate(&id);
    let t = settled(&id, "approval");
    let p = pane_prompts(&w, &t);
    assert!(p[3].contains(&format!("  - F1: {long}as a Markdown link (proof:")) && p[3].contains("as an HTML tag (proof:"), "{}", p[3]);
}

fn main_moves(w: &World, file: &str, body: &str) -> String { std::fs::write(w.root.join(file), body).unwrap(); git(&w.root, &["add", "-A"]); git(&w.root, &["commit", "-qm", "main moves"]); git(&w.root, &["rev-parse", "HEAD"]) }

#[test]
fn nothing_automatic_wakes_a_familys_stop_a_conflict_with_main_is_only_noted() {
    let w = local_world(json!({ "review.rounds": 9, "review.total": 20 }));
    let id = stopped(&w);
    let (n, reviewed) = (pane_prompts(&w, &task(&id)).len(), task(&id).arr("reviews").len());
    let head = git(std::path::Path::new(task(&id).s("worktree")), &["rev-parse", "HEAD"]);
    for (file, body) in [("other.txt", "main moves\n"), ("f.txt", "main's own\n")] {
        main_moves(&w, file, body);
        sw::housekeeping::housekeeping(&w.socket, sw::housekeeping::Force::Yes);
        let t = settle(&id);
        assert_eq!((t.s("stage"), motif(&t).0.as_str(), pane_prompts(&w, &t).len(), t.arr("reviews").len()), ("approval", "limite-revue", n, reviewed), "{file}: {}", t.s("msg"));
        assert_eq!(git(std::path::Path::new(t.s("worktree")), &["rev-parse", "HEAD"]), head, "{file}: main is not merged in");
    }
    assert!(task(&id).at("conflict").s("files").contains("f.txt") || task(&id).at("conflict").to_string().contains("f.txt"), "the conflict is noted: {}", task(&id).at("conflict"));
}

#[test]
fn a_reply_at_a_familys_stop_is_its_note_sent_after_the_findings_and_the_change_of_structure() {
    let w = world_of(json!({ "review.rounds": 9, "review.total": 20, "approve.coordinator": "yes" }));
    let id = stopped(&w);
    w.script(json!({ "worker": [work(6)], "reviewer": [back("", "unrelated")] }));
    { let _co = sw::who_speaks::from_afar("coordinator"); sw::actions::talk::reply(&id, "Keep exactly the same scope.", "coordinator").unwrap(); }
    let p = last_prompt(&w, &id);
    assert!(p.contains(g::STRUCTURE) && p.contains("- fourth form (repete F3, reprise 3)") && p.ends_with("Keep exactly the same scope."), "{p}");
}

#[test]
fn a_form_is_each_review_of_it_the_same_id_and_subject_with_another_proof_included() {
    let w = world_of(json!({ "review.rounds": 0 }));
    let same = |proof: &str, rep: bool| { let mut v = back(if rep { "F1" } else { "" }, "the store code is lost"); v["verdict"]["findings"][0]["proof"] = json!(proof); if rep { v["verdict"]["findings"][0]["id"] = json!("F1"); } v };
    w.script(json!({ "worker": (1..=4).map(work).collect::<Vec<_>>(), "reviewer": [same("as a Markdown link", false), same("as an HTML tag", true), same("in bold", true)] }));
    let id = w.add("Same id");
    delegate(&id);
    for _ in 0..2 { settled(&id, "approval"); fl::send_review(&id).unwrap(); }
    let t = settled(&id, "approval");
    assert_eq!(t.at("review").arr("findings")[0].i("reprises"), 2, "{}", t.at("review"));
    // as an older version saved them, then sent again
    let strip = |v: &mut Value| { for f in v["findings"].as_array_mut().into_iter().flatten() { if let Some(o) = f.as_object_mut() { o.remove("formes"); } } };
    sw::store::tasks::patch(&id, |t| { let mut rv = t.at("review").clone(); strip(&mut rv); t.put("review", rv); let mut h = t.arr("reviews").to_vec(); h.iter_mut().for_each(strip); t.put("reviews", h); }).unwrap();
    fl::send_review(&id).unwrap();
    let p = last_prompt(&w, &id);
    assert!(p.contains("Forms already seen:\n  - F1: the store code is lost (proof: as a Markdown link)\n  - F1: the store code is lost (proof: as an HTML tag)\n"), "{p}");
}

/// Every way to start or wake the agent, with no note: none goes through while the family's stop is held, whoever
/// asks, after any other stop has written over the task's motif too; the restart with its note alone does.
#[test]
fn while_a_familys_stop_is_held_nothing_starts_or_wakes_the_agent_without_a_note() {
    let w = local_world(json!({ "review.rounds": 9, "review.total": 20, "approve.coordinator": "yes" }));
    let id = stopped(&w);
    let n = pane_prompts(&w, &task(&id)).len();
    // a poll's own stop (the shared cap reached on a failed CI) writes over the motif: the stop holds all the same
    sw::store::tasks::patch(&id, |t| { t.put("autoRounds", json!({ "n": 20, "why": ["pr"] })); sw::finish::review_limit::mark(t, true); }).unwrap();
    let moved = std::cell::Cell::new(0);
    let entries: Vec<(&str, Box<dyn Fn() -> bool>)> = vec![
        ("delegate", Box::new(|| sw::actions::start::delegate_with(&id, vec![], Default::default()).is_ok())),
        ("retry", Box::new(|| fl::retry(&id).is_ok())),
        ("retry, empty note", Box::new(|| fl::send_error_noted(&id, " ").is_ok())),
        ("review", Box::new(|| fl::send_review(&id).is_ok())),
        ("fix", Box::new(|| fl::send_failure(&id).is_ok())),
        ("tell", Box::new(|| sw::actions::talk::tell(&id, "Go on.", false).is_ok())),
        ("the board's own turn (CI, pull request, conflict)", Box::new(|| sw::flow::send::send_own(&id, "CI failed.", "pr", false, Obj::new(), 0).is_ok())),
        ("delivered", Box::new(|| sw::flow::send::deliver(&task(&id), "Go on.", None, false).is_ok())),
        ("carry on", Box::new(|| sw::actions::limits::carry_on(&id, false).is_ok())),
        ("restart job (keeper, silent agent)", Box::new(|| { sw::delegate::jobs::restart_job(&id); false })),
        ("sync with main", Box::new(|| { moved.set(moved.get() + 1); main_moves(&w, "f.txt", &format!("main's own {}\n", moved.get())); sw::housekeeping::housekeeping(&w.socket, sw::housekeeping::Force::Yes); settle(&id); false })),
    ];
    for who in ["human", "coordinator"] {
        let _co = (who == "coordinator").then(|| sw::who_speaks::from_afar("coordinator"));
        for (name, go) in &entries {
            let ok = go();
            let t = task(&id);
            assert!(!ok, "{who}: {name} went through");
            assert_eq!((t.s("stage"), t.b("familyStop"), pane_prompts(&w, &t).len()), ("approval", true, n), "{who}: {name}: {}", t.s("msg"));
        }
    }
    // the restart with its note: the stop goes, the findings and the note go to the agent
    w.script(json!({ "worker": [work(9)], "reviewer": [back("", "unrelated")] }));
    fl::send_error_noted(&id, "Question first: which forms must the parser accept?").unwrap();
    let t = task(&id);
    assert!(!t.b("familyStop") && last_prompt(&w, &id).ends_with("Question first: which forms must the parser accept?"), "{}", last_prompt(&w, &id));
}

#[test]
fn two_forms_whose_proofs_differ_only_past_the_cut_stay_two() {
    let w = world_of(json!({ "review.rounds": 0 }));
    let start = "ran the parser on a FAX whose department is written around the store code, and saw ".repeat(10);
    let same = |end: &str, rep: bool| { let mut v = back(if rep { "F1" } else { "" }, "the store code is lost"); v["verdict"]["findings"][0]["proof"] = json!(format!("{start}{end}")); if rep { v["verdict"]["findings"][0]["id"] = json!("F1"); } v };
    w.script(json!({ "worker": (1..=4).map(work).collect::<Vec<_>>(), "reviewer": [same("MARKDOWN-LINK", false), same("HTML-TAG", true), same("BOLD", true)] }));
    let id = w.add("Long proofs");
    delegate(&id);
    for _ in 0..2 { settled(&id, "approval"); fl::send_review(&id).unwrap(); }
    settled(&id, "approval");
    fl::send_review(&id).unwrap();
    let p = last_prompt(&w, &id);
    let forms = p.split("Forms already seen:").nth(1).unwrap_or_default().split("\nChange the structure").next().unwrap_or_default().to_string();
    assert_eq!(forms.matches("\n  - F1: the store code is lost").count(), 2, "{p}");
    assert!(forms.contains("MARKDOWN-LINK") && forms.contains("HTML-TAG"), "what tells them apart is shown: {forms}");
}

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
