//! What may happen meanwhile: a task whose plan waits for your yes sleeps, and the yes wakes it to build; a turn in its
//! terminal while the board looks at it keeps it awake; what its agent reports while it is woken stands; a start that
//! fails leaves it asleep as it was, and what was to be sent can be sent again.
use crate::common;
use common::*;
use serde_json::json;
use sw::json::*;

fn resumed(w: &World, t: &Obj) -> bool { let a: Vec<String> = agent_of(w, t.at("link").s("pane")).arr("args").iter().map(text).collect(); a.iter().position(|x| x == "--resume").map(|i| a[i + 1] == "s1").unwrap_or(false) }

#[test]
fn a_plan_that_waits_for_your_yes_sleeps_and_the_yes_wakes_it_to_build() {
    let w = world_with(Opts { repo: true, settings: json!({ "plan.approve": "you" }), ..Default::default() });
    // its writer in a read-only mount, said outright as the plan tests do, so no machine needs one installed
    unsafe { std::env::set_var("HERDR_PROJECTS_SANDBOX", "bwrap") };
    w.script(json!({ "worker": [{ "plan": "# Plan\\n\\n1. Add f.txt.\\n", "note": "The plan is written." }, { "status": "working" }] }));
    let id = w.add("Work");
    delegate(&id);
    let t = settle(&id);
    assert_eq!(t.s("stage"), "plan", "{}", t.at("failure"));
    super::saved(&id);
    super::rest_for(&w, 2 * super::HOUR);
    assert!(task(&id).b("asleep"), "{:?}", task(&id));
    let mut b = common::board::open(&w.root, 40);
    b.s.sel = id.clone(); b.load();
    b.press(&["ctrl+l"]);
    let t = settle(&id);
    assert_eq!(t.s("stage"), "working", "{}", t.at("failure"));
    assert!(!t.b("asleep") && resumed(&w, &t), "{t:?}");
}

#[test]
fn a_turn_that_starts_while_the_board_looks_keeps_it_awake() {
    let w = world_with(Opts { repo: true, ..Default::default() });
    let (id, _) = super::waiting(&w, "question");
    let t = task(&id);
    super::pass(&w);
    sw::clock::advance(2 * super::HOUR);
    // the moment the board has listed its panes, its agent starts a turn and a dev server
    w.patch(|s| s["onList"] = json!({ "pane": t.at("link").s("pane"), "status": "working", "set": { "tool": true } }));
    super::pass(&w);
    let c = task(&id);
    assert!(!c.b("asleep") && c.at("link") == t.at("link"), "{c:?}");
    assert!(super::open(&w, t.at("link").s("workspace")));
}

#[test]
fn a_turn_that_starts_during_the_last_look_with_another_pane_still_to_look_at_keeps_it_awake() {
    let w = world_with(Opts { repo: true, ..Default::default() });
    let (id, _) = super::waiting(&w, "question");
    let t = task(&id);
    // a pane of yours beside it, at rest
    sw::herdr::Herdr::new(None).pane_split(t.at("link").s("pane"), t.s("worktree"), "right", &[]).unwrap();
    super::pass(&w);
    sw::clock::advance(2 * super::HOUR);
    // the first look lists its panes and finds all at rest; during the last one its agent starts a turn and a server
    w.patch(|s| s["onList"] = json!({ "skip": 1, "pane": t.at("link").s("pane"), "status": "working", "set": { "tool": true } }));
    super::pass(&w);
    let c = task(&id);
    assert!(w.state().at("onList").is_null(), "the last look listed its panes");
    assert!(!c.b("asleep") && c.at("link") == t.at("link"), "{c:?}");
    assert!(super::open(&w, t.at("link").s("workspace")));
}

#[test]
fn what_its_agent_reports_while_it_is_woken_stands() {
    let w = world_with(Opts { repo: true, ..Default::default() });
    let (id, _) = super::waiting(&w, "question");
    super::rest_for(&w, 2 * super::HOUR);
    assert!(task(&id).b("asleep"));
    w.script(json!({ "worker": [{ "status": "working" }] }));
    let i = id.clone();
    common::agents::ON_PROMPT.with(|c| *c.borrow_mut() = Some(Box::new(move || {
        sw::actions::filing::report(&i, sw::actions::filing::Report { state: "blocked".into(), motif: Some("message-tiers".into()), kind: "other".into(), msg: "Client must approve the repair.".into(), own: "agent", ..Default::default() }).unwrap();
    })));
    sw::flow::send::send_own(&id, "The review found two things to fix.", "review", false, Obj::new(), 0).unwrap();
    let t = task(&id);
    assert!(!t.b("asleep"), "{t:?}");
    assert_eq!((t.s("stage"), t.s("kind"), t.s("msg")), ("asks", "other", "Client must approve the repair."), "{t:?}");
}

#[test]
fn a_start_that_fails_leaves_it_asleep_and_what_was_to_be_sent_can_be_sent_again() {
    let w = world_with(Opts { repo: true, ..Default::default() });
    let (id, _) = super::waiting(&w, "question");
    super::rest_for(&w, 2 * super::HOUR);
    let before = task(&id);
    assert!(before.b("asleep"));
    w.patch(|s| s["missing"] = json!(["claude"]));
    let sent = json!({ "stage": "sync", "title": "Conflict with main", "agentCanFix": true, "sentAt": sw::clock::now() });
    assert!(sw::flow::send::send_own(&id, "Fix the conflict.", "conflict", true, obj(json!({ "failure": sent })), 0).is_err());
    let t = task(&id);
    assert!(t.b("asleep") && !t.at("link").b("pane"), "{t:?}");
    assert_eq!((t.s("stage"), t.at("failure"), t.at("expectedWake")), ("asks", &serde_json::Value::Null, &serde_json::Value::Null), "nothing reached it: as it was");
    assert!(w.state().arr("workspaces").iter().all(|x| !x.at("worktree").s("checkout_path").ends_with(before.s("worktree").rsplit('/').next().unwrap())), "the space it opened is closed again");
    // the outage is over: the same text goes, and wakes it
    w.patch(|s| s["missing"] = json!([]));
    w.script(json!({ "worker": [{ "status": "working" }] }));
    sw::flow::send::send_own(&id, "Fix the conflict.", "conflict", true, obj(json!({ "failure": sent })), 0).unwrap();
    let t = settle(&id);
    assert!(!t.b("asleep") && resumed(&w, &t), "{t:?}");
    assert!(prompts(&w, t.at("link").s("pane")).iter().any(|m| m.contains("Fix the conflict.")));
}
