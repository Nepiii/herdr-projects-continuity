//! A task that waits for the human is `needs you` everywhere the board shows it, herdr included (PRJ-115): its agent's
//! own question, a turn that ended on a question with no report, a conversation's (a chat only task) too, never one at rest. Its pane
//! gets `waiting=jean` and herdr's status words relabelled `needs you` (idle, done, unknown, blocked: never a shell or
//! an agent at rest); a wait a coordinator settles, or nobody's, gets neither.
use crate::common;
use common::*;
use serde_json::{json, Value};
use sw::flow::sidebar_entry::entry_of;
use sw::json::*;

fn with(base: &Obj, more: Value) -> Obj { let mut o = base.clone(); for (k, v) in more.as_object().unwrap() { o.insert(k.clone(), v.clone()); } o }
fn base(w: &World) -> Obj { let id = w.add("Mac request · 20261127-veille"); with(&task(&id), json!({ "agent": "claude", "app": "claude", "link": { "pane": "w1:p1", "socket": "x" } })) }
fn args(t: &Obj) -> String { sw::flow::sidebar::pane_args(&entry_of(t, "", sw::clock::now()), "").join(" ") }
/// herdr refuses one call that sets and clears the same field ("cannot set and clear the same metadata field").
fn labelled(a: &str) -> bool { !a.contains("--clear-state-labels") && ["idle", "done", "unknown", "blocked"].iter().all(|st| a.contains(&format!("--state-label {st}=needs you"))) }
fn chat(msg: &str) -> Value { json!({ "stage": "asks", "state": "blocked", "kind": "question", "chatOnly": true, "msg": msg, "note": msg }) }

#[test]
fn a_chat_that_asks_jean_is_needs_you_in_herdr_and_one_at_rest_is_not() {
    let w = world();
    let b = base(&w);
    let t = with(&b, chat("On garde le sable ou les galets ?"));
    assert_eq!(sw::shown::states::group_of(&sw::shown::states::as_row(&t)), "needs you");
    assert_eq!(entry_of(&t, "", sw::clock::now()).waiting, "jean");
    let a = args(&t);
    assert!(a.contains("--token waiting=jean") && labelled(&a), "{a}");
    assert!(a.contains("--display-agent asks you"), "{a}");
    let mut t = with(&b, chat("La demande est terminée. Tu peux fermer cette session."));
    t.put("state", "idle"); t.put("kind", "rest");
    let a = args(&t);
    assert!(a.contains("--display-agent at rest") && !a.contains("waiting=jean") && !labelled(&a), "{a}");
}

#[test]
fn herdrs_status_is_relabelled_only_for_a_wait_of_jeans_and_cleared_otherwise() {
    let w = world();
    let b = base(&w);
    let own = json!({ "stage": "asks", "state": "blocked", "kind": "question", "msg": "Sand or pebbles?", "note": "Sand or pebbles?", "blocked": { "at": 5, "n": 1, "kind": "question", "msg": "Sand or pebbles?" } });
    assert!(labelled(&args(&with(&b, own))));
    // A coordinator's to settle, at work, waiting on others, and a merge's yes (yours, but `ready to approve`, not needs
    // you): herdr's own words, no label of the board's.
    for patch in [
        json!({ "stage": "approval", "state": "blocked", "kind": "permission" }),
        json!({ "stage": "failed", "state": "error", "failure": { "title": "The check failed: 2 tests" } }),
        json!({ "stage": "working", "state": "working", "note": "Reading" }),
        json!({ "stage": "asks", "state": "blocked", "kind": "other", "msg": "Waits for the client", "blocked": { "at": 5, "kind": "other", "msg": "Waits for the client" } }),
    ] {
        let a = args(&with(&b, patch.clone()));
        assert!(a.starts_with("--clear-state-labels") && !a.contains("--state-label"), "{patch}: {a}");
    }
}

#[test]
fn a_turn_that_ended_on_a_question_with_no_report_needs_you_and_one_that_informs_stays_at_rest() {
    let w = world();
    let id = w.add("Ask without a report");
    let mut t = task(&id);
    // Its agent worked on what it was last asked and stopped (a stop the board handled), herdr reads it idle.
    let now = sw::clock::now();
    for (k, v) in [("stage", json!("working")), ("agent", json!("claude")), ("app", json!("claude")), ("armedAt", json!(now - 2000)), ("restAt", json!(now - 1000)), ("said", json!("J'ai regardé les deux pistes.\n\nOn garde le sable ou les galets ?"))] { t.put(k, v); }
    let live = json!({ "status": "idle", "agent": { "agent_status": "idle" }, "pane": {} });
    let s = sw::state::show(&t, &live, sw::clock::now());
    assert_eq!((s.state, s.kind.as_deref(), s.msg.as_str()), ("blocked", Some("question"), "On garde le sable ou les galets ?"));
    let mut shown = t.clone();
    sw::flow::live::pick(&mut shown, &s);
    assert_eq!(sw::shown::states::group_of(&sw::shown::states::as_row(&shown)), "needs you");
    assert_eq!(entry_of(&shown, "", sw::clock::now()).waiting, "jean");
    assert!(sw::escalate::waits_for_you(&shown, sw::clock::now()));
    // The same stop on information: at rest with no report, as before.
    t.put("said", "Fini, rien à signaler.");
    let s = sw::state::show(&t, &live, sw::clock::now());
    assert_eq!((s.state, s.msg.as_str()), ("working", sw::state::NO_REPORT));
}

#[test]
fn an_agent_whose_turn_ended_on_a_question_is_not_told_again_by_the_silent_reminder_and_the_yes_key_still_finishes_it() {
    let w = world_with(Opts { repo: true, settings: json!({ "worker.agent": "claude", "review.when": "never" }), ..Default::default() });
    sw::clock::set(Some(sw::clock::now()));
    let turn = json!({ "note": "Did it.", "hook": true, "ready": false });
    w.script(json!({ "worker": [turn, turn, turn] }));
    let id = w.add("Sort the mail");
    delegate(&id);
    settle(&id);
    let pane = task(&id).at("link").t("pane");
    // At rest with no report, its last line a question.
    set_status(&w, &pane, "working"); settle(&id);
    w.patch(|s| { let seq = s.i("seq") + 1; for p in s["panes"].as_array_mut().unwrap() { if p.s("pane_id") == pane { p["agent"]["completion"] = json!(seq); } } });
    set_status(&w, &pane, "idle"); settle(&id);
    // What it said last, as the board read it from its conversation.
    sw::store::tasks::set(&id, json!({ "said": "J'ai trié le courrier.\nOn archive les anciens ?" })).unwrap();
    let r = row(&id);
    assert_eq!((r.s("state"), r.s("kind"), r.s("note")), ("blocked", "question", "On archive les anciens ?"), "{r:?}");
    let keep = || { sw::keeper::tick_once(&w.socket, false); sw::runner::drain_jobs(&|j, id, x| { sw::jobs::run_job(j, id, x); flush(); }); flush(); };
    keep(); sw::clock::advance(16 * 60_000); keep(); keep();
    assert!(!prompts(&w, &pane).iter().any(|p| p.starts_with("Board: no turn")), "{:?}", prompts(&w, &pane));
    // The yes key still finishes it as it is, with what its agent said last (as a stop past board.stuckAfter).
    let mut b = common::board::open(&w.root, 34);
    b.s.sel = id.clone(); b.load();
    let text = b.screen(140).join("\n");
    assert!(text.contains("On archive les anciens ?") && text.contains(&format!("{} finish with what its agent said last", sw::board::keys::key_name("yes"))), "{text}");
    b.press(&["ctrl+l"]);
    assert_ne!(settle(&id).s("stage"), "working");
}
