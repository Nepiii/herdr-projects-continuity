//! Who starts a task stopped at the review limit again (`limite-revue`): the human alone, by a key of the board or in
//! their terminal. A session's `tell`, `retry`, `fix` and `review` are refused, and what an autopilot wake would do.
use super::limit::{limits, motif, tck_2053};
use super::total::{major, pass, settled, work};
use crate::common;
use common::pilot::{in_pane, ok, refused};
use common::*;
use serde_json::json;
use sw::json::*;

#[test]
fn at_the_limit_an_autopilot_wake_starts_nothing_again_wherever_the_task_stands() {
    use common::pilot::*;
    let w = pilot_world();
    let co = proj(&w);
    w.script(json!({ "coordinator": [{ "status": "working" }, { "status": "working" }], "worker": [{ "status": "working" }] }));
    ok(&["autopilot", "on", "--project", "proj", "--goal", "Docs", "--autopilot.every", "none", "--autopilot.startAtOnce", "no", "--autopilot.approve", "yes"]);
    tick(&w);
    in_pane(&w, &pane_of(&co));
    ok(&["add", "Mine", "--repo", "proj"]);
    let id = sw::store::tasks::list(Default::default()).into_iter().find(|t| t.s("title") == "Mine").unwrap().t("id");
    ok(&["delegate", &id]);
    settle(&id);
    assert!(sw::autopilot::turn::autopilot_turn(&co));
    for (stage, kind) in [("approval", ""), ("failed", ""), ("asks", "question"), ("asks", "permission")] {
        sw::store::tasks::reopen(&id, |t| {
            t.put("stage", stage); t.put("kind", kind); t.put("blocked", json!({ "motif": "limite-revue", "msg": "7" })); t.put("autoRounds", json!({ "n": 7, "why": ["check"] }));
            t.put("failure", json!({ "stage": "check", "title": "The check failed", "detail": "boom", "agentCanFix": true }));
            Ok(sw::store::tasks::Change::Write)
        }).unwrap();
        let before = task(&id);
        for args in [vec!["retry", &id], vec!["tell", &id, "Go on."], vec!["delegate", &id], vec!["approve", &id], vec!["fix", &id], vec!["review", &id]] { refused(&args); assert_eq!(task(&id), before, "{stage} {args:?}"); }
    }
    in_pane(&w, "");
}

#[test]
fn a_session_tell_cannot_restart_a_task_stopped_at_limite_revue() {
    use sw::who_speaks as ws;
    let w = limits(false);
    let id = tck_2053(&w);
    let before = task(&id);
    let pane = before.at("link").t("pane");
    let (sent, said) = (prompts(&w, &pane).len(), sw::store::files::read_lines(&sw::store::files::dir_of(&id).join("said-by.jsonl")).len());
    let tell = || refused(&["tell", &id, "Continue the review fixes."]);
    let same = |why: String| {
        assert!(why.contains("stopped at the review limit (limite-revue): only the human starts it again"), "{why}");
        assert_eq!(task(&id), before);
        assert_eq!((prompts(&w, &pane).len(), sw::store::files::read_lines(&sw::store::files::dir_of(&id).join("said-by.jsonl")).len()), (sent, said), "nothing sent, nothing noted");
    };
    in_pane(&w, &pane); // its own agent's pane
    same(tell());
    in_pane(&w, "");
    for m in ["CLAUDECODE", "AI_AGENT", "CODEX_THREAD_ID"] { unsafe { std::env::set_var(m, "1") } same(tell()); unsafe { std::env::remove_var(m) } }
    ws::set_terminal(Some(false)); // nothing says who it is
    same(tell());
    ws::set_terminal(Some(true));
    for by in ["session", "coordinator", "", "You", "jean"] { let _as = ws::from_afar(by); same(tell()); }
    // the human's own words start it again: a key of the board, then (below) their terminal
    let _key = ws::by_key();
    sw::actions::talk::reply(&id, "Go on.", "you").unwrap();
    assert_eq!((task(&id).s("stage"), motif(&id).as_str()), ("working", ""));
}

#[test]
fn the_humans_tell_in_their_terminal_restarts_it() {
    let w = limits(false);
    let id = tck_2053(&w);
    in_pane(&w, "");
    ok(&["tell", &id, "Go on."]);
    assert_eq!((task(&id).s("stage"), motif(&id).as_str()), ("working", ""));
}

#[test]
fn of_restarts_in_the_same_instant_one_goes_through() {
    let w = limits(false);
    let id = tck_2053(&w);
    let (cur, start) = (task(&id), std::sync::Barrier::new(8));
    let won: usize = std::thread::scope(|s| {
        let all: Vec<_> = (0..8).map(|_| s.spawn(|| {
            let _you = sw::who_speaks::by_key();
            start.wait();
            sw::store::tasks::update_wait(&id, 10000, |t| { sw::actions::talk::rearm_from(&cur, t, false, true, false)?; Ok(sw::store::tasks::Change::Write) }).is_ok() as usize
        })).collect();
        all.into_iter().map(|t| t.join().unwrap()).sum()
    });
    assert_eq!((won, task(&id).s("stage")), (1, "working"));
}

#[test]
fn only_the_humans_retry_starts_the_task_again_with_its_counts_at_0() {
    let w = limits(false);
    let id = tck_2053(&w);
    let before = task(&id);
    // a session's: refused, as before the motif
    unsafe { std::env::set_var("CLAUDECODE", "1") }
    use sw::actions::finish_line as fl;
    for said in [fl::retry(&id), fl::send_error(&id), fl::send_review(&id), fl::send_failure(&id)] { assert!(said.err().unwrap().msg.contains("only the human")); }
    unsafe { std::env::remove_var("CLAUDECODE") }
    assert_eq!(task(&id), before);
    w.script(json!({ "worker": (20..29).map(|n| work(n, true)).collect::<Vec<_>>(), "reviewer": [major("Again"), pass()] }));
    // asked by another machine whose caller is an agent's session, or says nothing: the same
    for by in ["session", ""] { let _as = sw::who_speaks::from_afar(by); assert!(fl::retry(&id).is_err()); }
    assert_eq!(task(&id), before);
    ok(&["retry", &id]);
    let sent = prompts(&w, before.at("link").s("pane")).len();
    assert!(refused(&["retry", &id]).contains("no agent error"), "a second retry sends nothing more");
    assert_eq!(prompts(&w, before.at("link").s("pane")).len(), sent);
    let t = task(&id);
    assert_eq!((t.s("stage"), motif(&id).as_str(), t.i("reviewRounds"), sw::finish::rounds::spent(&t)), ("working", "", 0, 0));
    let t = settled(&id, "approval");
    assert_eq!((t.s("stage"), motif(&id).as_str(), sw::finish::rounds::spent(&t)), ("approval", "", 1), "one round of its own again: {}", t.at("failure"));
    assert!(t.s("msg").starts_with("Approve to merge? Review: Pass"), "{}", t.s("msg"));
}
