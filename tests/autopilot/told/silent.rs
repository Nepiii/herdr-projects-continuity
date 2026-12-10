//! A coordinator that takes no turn on what the board sent it is told again, twice at most, then the tasks named need
//! you (silent/coordinator.rs). In the keeper's order.
mod held;
use super::{hello, its, keep as news, ready, said};
use crate::common;
use common::pilot::*;
use common::*;
use serde_json::json;
use sw::json::*;

fn keep(w: &World) { news(w); sw::silent::tick(&w.socket, &sw::autopilot::limits::board_tasks(), sw::clock::now()); news(w); }
/// Its program sits at its prompt: what was typed in started no turn.
fn untaken(w: &World, co: &sw::coordinator::co::Co) {
    let (pane, seq) = (pane_of(co), sw::coordinator::state::get(co).unwrap().arr("silent").last().map(|x| x.at("seq").clone()).unwrap_or_default());
    w.patch(|s| { for p in s["panes"].as_array_mut().unwrap() { if p.s("pane_id") == pane { p["agent"]["status"] = json!("idle"); p["agent"]["completion"] = seq.clone(); } } });
}

/// The group its row is in; its line says why.
fn stands(id: &str) -> String {
    let r = sw::shown::states::as_row(&row(id));
    let said = sw::shown::row_says::sentence(&r).text();
    assert!(said.contains("Session silencieuse"), "{said}");
    sw::shown::states::group_of(&r).to_string()
}
fn reminders(w: &World, co: &sw::coordinator::co::Co) -> usize { said(w, co).iter().filter(|p| p.starts_with("Board: no turn")).count() }
fn three_times(w: &World, co: &sw::coordinator::co::Co) { for _ in 0..3 { minutes(15); keep(w); untaken(w, co); keep(w); } }

#[test]
fn told_again_after_fifteen_minutes_twice_then_the_task_needs_you_until_it_takes_a_turn() {
    let w = pilot_world();
    let co = proj(&w); news_on(&co);
    hello(&w, &co);
    let id = its(&w, &co, "Fix the login");
    news(&w);
    ready(&id);
    news(&w); untaken(&w, &co);
    assert_eq!(said(&w, &co).len(), 1);
    minutes(14); keep(&w);
    assert_eq!(said(&w, &co).len(), 1);
    minutes(1); keep(&w); untaken(&w, &co); keep(&w);
    let all = said(&w, &co);
    assert!(all.len() == 2 && all[1].starts_with("Board: no turn") && all[1].contains("(Fix the login) is ready to approve"), "{all:?}");
    minutes(15); keep(&w); untaken(&w, &co); keep(&w);
    assert_eq!(said(&w, &co).len(), 3);
    minutes(15); keep(&w); keep(&w);
    let t = task(&id);
    assert_eq!((t.s("stage"), sw::notify::event_of(&t)), ("approval", "needs you"));
    assert_eq!(stands(&id), "needs you");
    for _ in 0..4 { minutes(20); keep(&w); }
    assert_eq!(said(&w, &co).len(), 3, "no more, and the mark is no news");
    end_turn(&w, &co); keep(&w);
    assert_eq!(sw::notify::event_of(&task(&id)), "ready to approve");
}

#[test]
fn one_that_took_its_turn_is_in_one_or_was_stopped_by_you_is_not_told_again() {
    for case in ["took", "busy", "stopped"] {
        let w = pilot_world();
        let co = proj(&w); news_on(&co);
        hello(&w, &co);
        let id = its(&w, &co, "Fix the login");
        news(&w);
        ready(&id);
        news(&w); untaken(&w, &co);
        let pane = pane_of(&co);
        match case { "took" => { end_turn(&w, &co); } "busy" => busy(&w, &co), _ => { sw::coordinator::requests::stop(co.clone()).unwrap(); news(&w); } }
        for _ in 0..4 { minutes(16); keep(&w); }
        if case == "stopped" { assert!(sw::coordinator::state::get(&co).unwrap().b("stopped") && said(&w, &co).is_empty()); continue; } // its pane is closed
        assert_eq!(prompts(&w, &pane).iter().filter(|p| p.starts_with("Board")).count(), 1, "{case}");
        assert_eq!(sw::notify::event_of(&task(&id)), "ready to approve", "{case}");
    }
}

#[test]
fn one_whose_program_is_gone_is_started_with_what_waits() {
    let w = pilot_world();
    let co = proj(&w); news_on(&co);
    hello(&w, &co);
    let id = its(&w, &co, "Fix the login");
    news(&w);
    ready(&id);
    news(&w); untaken(&w, &co);
    let pane = pane_of(&co);
    w.patch(|s| { for p in s["panes"].as_array_mut().unwrap() { if p.s("pane_id") == pane { p["agent"] = json!(null); } } });
    minutes(16); keep(&w);
    assert!(said(&w, &co).iter().any(|p| p.starts_with("Board: no turn")), "{:?}", said(&w, &co));
}
/// herdr as the test's own, but no agent can be started.
struct NoStart(std::rc::Rc<dyn sw::herdr::cli::Fake>, std::cell::Cell<usize>);
impl sw::herdr::cli::Fake for NoStart {
    fn run(&self, args: &[String], input: &str) -> sw::herdr::cli::Ran {
        if args.windows(2).any(|a| a[0] == "agent" && a[1] == "start") { self.1.set(self.1.get() + 1); return sw::herdr::cli::Ran { status: 1, stdout: String::new(), stderr: format!("{}\n", json!({ "id": "fake", "error": { "code": "failed", "message": "no" } })) }; }
        self.0.run(args, input)
    }
    fn kids(&self, pid: i64) -> Vec<i64> { self.0.kids(pid) }
    fn ask(&self, m: &str, p: &serde_json::Value) -> Result<serde_json::Value, sw::herdr::cli::HerdrError> { self.0.ask(m, p) }
    fn found(&self) -> bool { self.0.found() }
}
#[test]
fn words_that_could_not_go_in_are_tried_again_twice_then_the_task_needs_you() {
    let w = pilot_world();
    let co = proj(&w); news_on(&co);
    hello(&w, &co);
    let id = its(&w, &co, "Fix the login");
    news(&w);
    let pane = pane_of(&co);
    w.patch(|s| { for p in s["panes"].as_array_mut().unwrap() { if p.s("pane_id") == pane { p["agent"] = json!(null); } } });
    let no = std::rc::Rc::new(NoStart(sw::herdr::cli::fake().unwrap(), Default::default()));
    sw::herdr::cli::set_fake(Some(no.clone()));
    ready(&id);
    news(&w); keep(&w);
    let first = no.1.get();
    assert!(first > 0);
    let n = || sw::coordinator::state::get(&co).unwrap().arr("silent")[0].i("n");
    for i in 1..=2 { let was = no.1.get(); minutes(16); keep(&w); keep(&w); assert!(n() == i && no.1.get() > was, "try {i}"); }
    let tries = no.1.get();
    for _ in 0..4 { minutes(16); keep(&w); }
    assert_eq!((n(), no.1.get()), (2, tries));
    assert_eq!(sw::notify::event_of(&task(&id)), "needs you");
    sw::herdr::cli::set_fake(Some(no.0.clone()));
}

/// Given up on its news of one task.
fn given_up(w: &World, co: &sw::coordinator::co::Co, end: fn(&str)) -> String {
    hello(w, co);
    let id = its(w, co, "Fix the login");
    news(w);
    end(&id);
    news(w); untaken(w, co);
    for _ in 0..3 { minutes(16); keep(w); untaken(w, co); keep(w); }
    assert_eq!(sw::notify::event_of(&task(&id)), "needs you");
    id
}
#[test]
fn a_new_message_it_takes_its_turn_on_takes_the_mark_off() {
    let w = pilot_world();
    let co = proj(&w); news_on(&co);
    let id = given_up(&w, &co, ready);
    sw::coordinator::requests::send(&w.root, "still there?", false, "", co.clone()).unwrap();
    news(&w); untaken(&w, &co); keep(&w);
    assert_eq!(sw::notify::event_of(&task(&id)), "needs you");
    end_turn(&w, &co); keep(&w); keep(&w);
    assert_eq!(sw::notify::event_of(&task(&id)), "ready to approve");
}
#[test]
fn a_merged_task_its_news_named_is_under_needs_you_and_you_are_told_once() {
    let w = pilot_world();
    let co = proj(&w); news_on(&co);
    let id = given_up(&w, &co, super::merged);
    let t = task(&id);
    assert_eq!((t.s("stage"), stands(&id)), ("done", "needs you".into()));
    sw::notify::notify_pass(&[t]);
    let at = task(&id).at("notice").clone();
    assert_eq!(at.s("event"), "needs you");
    sw::notify::notify_pass(&[task(&id)]);
    assert_eq!(task(&id).at("notice"), &at);
}

#[test]
fn an_event_an_autopilot_wake_said_is_told_again_too() {
    let w = pilot_world();
    let co = proj(&w);
    super::piloted(&w, &co, "done");
    let id = its(&w, &co, "Fix the login");
    news(&w);
    super::merged(&id);
    news(&w); untaken(&w, &co);
    assert!(prompts_of(&w, &co).last().unwrap().starts_with("Autopilot:"), "{:?}", prompts_of(&w, &co));
    three_times(&w, &co);
    assert_eq!(reminders(&w, &co), 2, "{:?}", prompts_of(&w, &co));
    assert_eq!(stands(&id), "needs you");
}
#[test]
fn a_message_an_agent_of_a_task_sent_marks_that_task() {
    let w = pilot_world();
    let co = proj(&w); news_on(&co);
    hello(&w, &co);
    let id = w.add("Sender");
    sw::coordinator::requests::send_as(&w.root, "which branch?", false, "", co.clone(), json!({ "task": id, "role": "agent" })).unwrap_or_else(|e| panic!("{}", e.msg));
    news(&w); untaken(&w, &co);
    three_times(&w, &co);
    assert_eq!(reminders(&w, &co), 2, "{:?}", prompts_of(&w, &co));
    assert_eq!(stands(&id), "needs you");
}
#[test]
fn a_new_message_does_not_put_off_the_first_one_s_reminder() {
    let w = pilot_world();
    let co = proj(&w); news_on(&co);
    hello(&w, &co);
    let id = its(&w, &co, "Fix the login");
    news(&w);
    ready(&id);
    news(&w); untaken(&w, &co);
    minutes(14);
    sw::coordinator::requests::send(&w.root, "also this", false, "", co.clone()).unwrap_or_else(|e| panic!("{}", e.msg));
    news(&w); untaken(&w, &co); keep(&w);
    minutes(1); keep(&w); untaken(&w, &co);
    let all = said(&w, &co);
    assert!(reminders(&w, &co) == 1 && all.last().unwrap().contains("(Fix the login)") && !all.last().unwrap().contains("also this"), "{all:?}");
    minutes(14); keep(&w); untaken(&w, &co);
    assert!(said(&w, &co).last().unwrap().contains("also this"), "{:?}", said(&w, &co));
}
#[test]
fn news_of_what_is_no_longer_so_marks_nothing_and_a_mark_is_of_one_time_only() {
    let w = pilot_world();
    let co = proj(&w); news_on(&co);
    hello(&w, &co);
    let id = its(&w, &co, "Fix the login");
    news(&w);
    ready(&id);
    news(&w); untaken(&w, &co);
    set_stage(&id, "working");
    three_times(&w, &co);
    assert_eq!(sw::notify::event_of(&task(&id)), "");
    // Marked as ready, then back at work, then ready again: the old mark is gone.
    super::set(&id, json!({ "stage": "approval", "silentCo": { "stage": "approval" } }));
    set_stage(&id, "working");
    keep(&w);
    set_stage(&id, "approval");
    assert_eq!(sw::notify::event_of(&task(&id)), "ready to approve");
}
fn set_stage(id: &str, s: &str) { super::set(id, json!({ "stage": s })); }

#[test]
fn what_was_given_up_on_starts_nothing_more_and_is_told_once_the_program_runs() {
    let w = pilot_world();
    let co = proj(&w); news_on(&co);
    hello(&w, &co);
    let (a, b) = (its(&w, &co, "One"), its(&w, &co, "Two"));
    news(&w);
    let pane = pane_of(&co);
    w.patch(|s| { for p in s["panes"].as_array_mut().unwrap() { if p.s("pane_id") == pane { p["agent"] = json!(null); } } });
    let no = std::rc::Rc::new(NoStart(sw::herdr::cli::fake().unwrap(), Default::default()));
    sw::herdr::cli::set_fake(Some(no.clone()));
    ready(&a);
    news(&w); keep(&w);
    for _ in 0..3 { minutes(16); keep(&w); keep(&w); }
    assert_eq!(stands(&a), "needs you");
    sw::herdr::cli::set_fake(Some(no.0.clone()));
    ready(&b);
    news(&w); untaken(&w, &co);
    assert_eq!(stands(&a), "needs you", "until it takes a turn");
    keep(&w);
    let all = said(&w, &co);
    assert!(all.len() == 2 && all[0].contains("(Two)") && !all[0].contains("(One)") && all[1].contains("(One)"), "{all:?}");
    end_turn(&w, &co); keep(&w);
    assert_eq!(sw::notify::event_of(&task(&a)), "ready to approve");
}
#[test]
fn a_task_that_waits_for_you_is_never_told_again_to_its_coordinator() {
    for case in ["motif", "client", "queued", "after", "usage"] {
        let w = pilot_world();
        let co = proj(&w); news_on(&co);
        hello(&w, &co);
        let id = its(&w, &co, "Fix the login");
        news(&w);
        match case {
            "motif" | "client" => { sw::actions::filing::report(&id, sw::actions::filing::Report { state: "blocked".into(), motif: Some(if case == "motif" { "acces" } else { "client" }.into()), msg: "The key?".into(), own: "agent", ..Default::default() }).unwrap_or_else(|e| panic!("{}", e.msg)); }
            _ => ready(&id),
        }
        news(&w); untaken(&w, &co);
        match case {
            "queued" | "after" => set_stage(&id, case),
            "usage" => super::set(&id, json!({ "stage": "failed", "agent": "codex", "failure": { "stage": "agent", "at": sw::clock::now(), "detail": "You've hit your weekly limit · try again in 20 hours" } })),
            _ => {}
        }
        assert_eq!(said(&w, &co).len(), 1, "{case}");
        for _ in 0..4 { minutes(16); keep(&w); untaken(&w, &co); }
        assert_eq!(reminders(&w, &co), 0, "{case}");
        assert!(!sw::silent::flagged(&task(&id)), "{case}");
    }
}
