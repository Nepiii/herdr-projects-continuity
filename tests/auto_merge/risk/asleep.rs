//! A risky task whose space is closed (its agent asleep, or its space closed by hand) is reviewed all the same: the board
//! opens a space on its worktree for the reviewer, wakes no agent, and closes it again. A risk review with no verdict is
//! asked again, by the board once, then each time the task comes back to its yes, also on the same commit; a verdict
//! given is never made again on it.
use super::*;
use crate::sleep::{open, rest_for, saved, HOUR};

const FILE: &str = "acme-gateway/app.mjs";
fn big(first: &str, last: &str) -> String { format!("{first}\n{}\n{last}\n", (2..20).map(|i| format!("line {i}")).collect::<Vec<_>>().join("\n")) }
fn handled(why: &str) -> Value { json!({ "verdict": { "meets": true, "text": why, "findings": [] } }) }
fn started(w: &World, suffix: &str) -> usize { let re = regex::Regex::new(&format!(r"^agent start \S+-{suffix}(-\d+)? ")).unwrap(); calls(w).iter().filter(|c| re.is_match(c)).count() }
fn opens(w: &World) -> usize { calls(w).iter().filter(|c| c.starts_with("worktree open ")).count() }
fn as_coordinator<T>(f: impl FnOnce() -> T) -> T { let _co = sw::who_speaks::from_afar("coordinator"); f() }

/// A risky task that waits for its yes with a passed risk review, on a file main also has; `check` is its check.
fn waits_at_approval(check: &str) -> (World, String) {
    let w = kept(json!({ "merge.by": "you", "review.when": "repos", "check.command": check }));
    common::pilot::cli(&["set", "approve.coordinator", "yes"]).unwrap();
    declare(&w, Some("acme-gateway/\n"));
    on_main(&w, FILE, &big("line 1", "line 20"));
    let n = 4;
    w.script(json!({ "worker": [{ "files": { FILE: big("TASK", "line 20") }, "commit": "v1", "note": "Did v1." }, { "note": "Nothing to change." }, { "note": "Nothing to change." }],
        "reviewer": vec![json!({ "verdict": { "meets": true, "text": "Looked at it.", "findings": [] } }); n], "qa": vec![json!({ "qa": {} }); n], "risk": (0..n).map(|i| handled(&format!("Verdict {i}."))).collect::<Vec<_>>() }));
    let id = add(&w, "", &[]);
    delegate(&id);
    let t = settle(&id);
    assert_eq!((t.s("stage"), t.at("risk").s("class"), t.at("riskReview").at("meets")), ("approval", "risqué", &json!(true)), "{}", json!(t));
    saved(&id);
    (w, id)
}
fn sleeps(w: &World, id: &str) { rest_for(w, HOUR + 60000); assert!(task(id).b("asleep"), "{}", json!(task(id))); }
/// Its yes given, main having moved in the file that makes it risky: brought up to date with no conflict, it asks anew.
fn approved_then_main_moves(w: &World, id: &str) -> Obj {
    on_main(w, FILE, &big("line 1", "MAIN"));
    as_coordinator(|| approve(id, None, false)).unwrap();
    settle(id)
}

/// Asleep, approved, main moved: judged again, its agent left asleep. `reviews`: the ordinary reviews it had in all.
fn judged_asleep(check: &str, reviews: usize) {
    let (w, id) = waits_at_approval(check);
    sleeps(&w, &id);
    let before = task(&id);
    let t = approved_then_main_moves(&w, &id);
    assert_eq!(t.s("stage"), "approval", "{}", json!(t));
    assert_ne!(t.s("reviewedHead"), before.s("reviewedHead"));
    let v = t.at("riskReview");
    assert_eq!((v.s("head"), v.s("error"), v.at("meets"), v.s("effort")), (t.s("reviewedHead"), "", &json!(true), "high"), "{v}");
    assert!(t.at("qa").s("error").is_empty() && t.at("qa").s("head") == t.s("reviewedHead"), "{}", t.at("qa"));
    assert_eq!((started(&w, "r"), started(&w, "k")), (reviews, 2), "{:?}", calls(&w));
    // Its agent was not woken: it still sleeps, no pane is its own, and the space opened for the review is closed.
    assert!(t.b("asleep") && !t.at("link").b("pane") && t.at("link").at("reviewer").is_null(), "{}", json!(t));
    assert!(!calls(&w).iter().any(|c| c.starts_with("agent start ") && c.contains("--resume")), "{:?}", calls(&w));
    assert!(!w.state().arr("workspaces").iter().any(|x| x.at("worktree").s("checkout_path") == t.s("worktree")), "{}", w.state().at("workspaces"));
    as_coordinator(|| approve(&id, None, false)).unwrap();
    assert_eq!(settle(&id).s("stage"), "done");
}
#[test]
fn asleep_approved_and_main_moved_it_is_judged_again_and_waits_with_a_verdict() { judged_asleep("true", 1); }
/// With no check to prove the merge of main, its review does not stand: the ordinary review runs again too.
#[test]
fn the_ordinary_review_of_a_sleeping_task_runs_too() { judged_asleep("", 2); }
#[test]
fn a_space_closed_by_hand_is_opened_again_for_the_review() {
    let (w, id) = waits_at_approval("true");
    let ws = task(&id).at("link").t("workspace");
    sw::herdr::Herdr::new(None).workspace_close(&ws).unwrap();
    assert!(!open(&w, &ws));
    let t = approved_then_main_moves(&w, &id);
    assert_eq!((t.s("stage"), t.at("riskReview").s("head"), t.at("riskReview").s("error")), ("approval", t.s("reviewedHead"), ""), "{}", json!(t));
}
#[test]
fn a_risk_review_with_no_verdict_is_asked_again_by_the_board_once() {
    let (w, id) = waits_at_approval("true");
    sleeps(&w, &id);
    w.patch(|s| s["openFails"] = json!(2)); // the QA's space, then the risk review's first one
    let t = approved_then_main_moves(&w, &id);
    assert_eq!((t.s("stage"), t.at("riskReview").s("error"), t.at("riskReview").at("meets")), ("approval", "", &json!(true)), "{}", json!(t));
}
#[test]
fn a_space_that_cannot_be_opened_says_why_refuses_the_coordinator_and_the_next_finish_judges_the_same_commit() {
    let (w, id) = waits_at_approval("true");
    sleeps(&w, &id);
    w.patch(|s| s["openFails"] = json!(99));
    let t = approved_then_main_moves(&w, &id);
    assert_eq!((t.s("stage"), opens(&w)), ("approval", 3), "the QA once, the risk review twice: {}", json!(t));
    let why = "the task's space is closed, and herdr could not open it again: no terminal could be opened";
    assert_eq!(t.at("riskReview").s("error"), why);
    assert!(t.b("asleep"), "{}", json!(t));
    assert!(t.s("msg").contains(&format!("pas de verdict ({why})")) && t.s("msg").contains(&format!("herdr-projects tell {id} ")), "{}", t.s("msg"));
    for anyway in [false, true] {
        let e = as_coordinator(|| sw::actions::finish_line::approve_with(&id, None, anyway, "raison")).err().expect("an error is no yes").msg;
        assert!(e.contains(&format!("gave no verdict ({why})")) && e.contains(&format!("herdr-projects tell {id} ")) && e.contains("same commit"), "{e}");
    }
    // The way it names works: its agent changes nothing, and the review runs on the same commit.
    w.patch(|s| s["openFails"] = json!(0));
    let (head, k, r) = (t.t("reviewedHead"), started(&w, "k"), started(&w, "r"));
    sw::actions::talk::reply(&id, "Nothing to change: finish again.", "you").unwrap();
    let t = settle(&id);
    assert_eq!((t.s("stage"), t.s("reviewedHead"), started(&w, "k"), started(&w, "r")), ("approval", head.as_str(), k + 1, r), "{}", json!(t));
    let v = t.at("riskReview");
    assert_eq!((v.s("head"), v.s("error"), v.at("meets")), (head.as_str(), "", &json!(true)), "{v}");
    assert!(t.s("msg").contains("risques maîtrisés") && t.s("msg").contains("Pull request: "), "{}", t.s("msg"));
    as_coordinator(|| approve(&id, None, false)).unwrap();
    assert_eq!(settle(&id).s("stage"), "done");
}
#[test]
fn a_verdict_given_is_not_made_again_on_the_same_commit() {
    let (w, id) = waits_at_approval("true");
    let (verdict, msg) = (task(&id).at("riskReview").clone(), task(&id).t("msg"));
    sw::actions::talk::reply(&id, "What does it do?", "you").unwrap();
    let t = settle(&id);
    assert_eq!((t.s("stage"), started(&w, "k"), t.at("riskReview"), t.s("msg")), ("approval", 1, &verdict, msg.as_str()), "{}", json!(t));
}
#[test]
fn a_space_the_task_took_back_meanwhile_stays_open_when_its_reviewer_goes() {
    let (w, id) = waits_at_approval("true");
    sleeps(&w, &id);
    let t = task(&id);
    let api = sw::flow::task::h(&t);
    let made = sw::flow::tabs::open_reviewer_tab(&api, &t, 0, "", t.s("worktree"), &[], None).unwrap();
    let rv = json!({ "tab": made.tab, "pane": made.pane, "terminal": made.terminal, "space": made.space, "agent": "x-k", "kind": "claude" });
    assert!(open(&w, &made.space), "{}", w.state().at("workspaces"));
    // Its agent is woken in that very space while the reviewer sits there.
    sw::sleep::wake::reopen_space(&id).unwrap();
    assert_eq!(task(&id).at("link").s("workspace"), made.space);
    sw::flow::tabs::close_reviewer_tab(&api, &id, &rv);
    assert!(open(&w, &made.space) && api.pane_get(&made.pane).is_none(), "only the reviewer's tab went");
}
