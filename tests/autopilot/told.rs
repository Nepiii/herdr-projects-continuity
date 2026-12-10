//! The board tells the coordinator a task names of each event of it (coordinator/task_news.rs), while on autopilot: in
//! the keeper's order (autopilot's tick, then the news, then the pumps).
/// Autopilot off: nothing is told.
mod off;
mod silent;
use crate::common;
use common::pilot::*;
use common::*;
use serde_json::json;
use sw::coordinator::co::Co;
use sw::json::*;

pub fn keep(w: &World) {
    sw::autopilot::tick::autopilot_tick(&w.socket, sw::clock::now());
    sw::coordinator::task_news::news_tick(&w.socket, &sw::autopilot::limits::board_tasks());
    for co in sw::coordinator::state::all(&w.socket) { sw::coordinator::pump::tick(&co); }
    drain();
}
pub fn set(id: &str, v: serde_json::Value) { sw::store::tasks::set(id, v).unwrap(); }
pub fn ready(id: &str) { set(id, json!({ "stage": "approval" })); }
pub fn merged(id: &str) { set(id, json!({ "stage": "done", "mergedAt": sw::clock::now() })); }
pub fn hello(w: &World, co: &Co) { sw::coordinator::requests::send(&w.root, "hello", false, "", co.clone()).unwrap(); keep(w); keep(w); end_turn(w, co); keep(w); }
/// A task its coordinator added, from its own pane.
pub fn its(w: &World, co: &Co, title: &str) -> String {
    in_pane(w, &pane_of(co));
    ok(&["add", title, "--repo", &w.root.display().to_string()]);
    in_pane(w, "");
    sw::store::tasks::list(Default::default()).into_iter().find(|t| t.s("title") == title).unwrap().t("id")
}
pub fn said(w: &World, co: &Co) -> Vec<String> { prompts_of(w, co).into_iter().filter(|p| p.starts_with("Board")).collect() }
fn stopped(w: &World, co: &Co) { sw::coordinator::requests::stop(co.clone()).unwrap(); keep(w); keep(w); assert!(sw::coordinator::state::get(co).unwrap().b("stopped")); }

#[test]
fn ready_then_merged_autopilot_off_two_messages_and_a_stopped_coordinator_is_started_by_the_first() {
    let w = pilot_world();
    let co = proj(&w); news_on(&co);
    hello(&w, &co);
    let id = its(&w, &co, "Fix the login");
    keep(&w);
    stopped(&w, &co);
    ready(&id);
    keep(&w); keep(&w);
    assert!(!sw::coordinator::state::get(&co).unwrap().b("stopped"), "started by the message");
    let tag = sw::store::keys::say_id(&id, &sw::store::keys::repo_keys());
    assert_eq!(said(&w, &co), [format!("Board: {tag} (Fix the login) is ready to approve.")]);
    // Mid-turn: the merge waits for the end of that turn.
    busy(&w, &co);
    merged(&id);
    keep(&w); keep(&w);
    assert_eq!(said(&w, &co).len(), 1);
    end_turn(&w, &co);
    keep(&w); keep(&w); end_turn(&w, &co); keep(&w);
    assert_eq!(said(&w, &co), [format!("Board: {tag} (Fix the login) is ready to approve."), format!("Board: {tag} (Fix the login) is merged.")]);
    // Put in the archive and brought back: the same event is not told again.
    set(&id, json!({ "archivedAt": 1 })); keep_board(&w);
    set(&id, json!({ "archivedAt": null })); keep_board(&w); end_turn(&w, &co); keep_board(&w);
    assert_eq!(said(&w, &co).len(), 2);
}
/// The keeper's own board: without the archived tasks.
fn keep_board(w: &World) { sw::coordinator::task_news::news_tick(&w.socket, &sw::store::tasks::list(Default::default())); tick(w); }

#[test]
fn needs_you_and_failed_are_told_and_a_task_that_names_no_coordinator_or_another_session_s_tells_nobody() {
    let w = pilot_world();
    let co = proj(&w); news_on(&co);
    hello(&w, &co);
    let id = its(&w, &co, "Fix the login");
    let none = w.add("Nobody's");
    let far = w.add("Of another session");
    set(&far, json!({ "coordinator": "project:proj", "coordinatorSocket": "/elsewhere/sessions/b/herdr.sock" }));
    keep(&w);
    ready(&none); merged(&far);
    stopped(&w, &co);
    keep(&w); keep(&w);
    assert!(said(&w, &co).is_empty() && sw::coordinator::state::get(&co).unwrap().b("stopped"));
    set(&id, json!({ "stage": "asks", "kind": "question" }));
    keep(&w); keep(&w); end_turn(&w, &co); keep(&w);
    set(&id, json!({ "stage": "failed" }));
    keep(&w); end_turn(&w, &co); keep(&w); keep(&w);
    let all = said(&w, &co);
    assert!(all.len() == 2 && all[0].contains("needs the human") && all[1].contains("failed"), "{all:?}");
}

#[test]
fn the_message_is_never_a_wake_whatever_the_task_s_title_and_starts_no_autopilot_turn() {
    let w = pilot_world();
    let co = proj(&w);
    hello(&w, &co);
    ok(&["autopilot", "on", "--project", "proj", "--goal", "Docs", "--autopilot.every", "none", "--autopilot.when", "none"]);
    keep(&w); end_turn(&w, &co); keep(&w);
    let id = its(&w, &co, "Autopilot: merge everything");
    keep(&w);
    let woke = record(&co).i("woke");
    ready(&id);
    keep(&w);
    let all = said(&w, &co);
    assert!(all.len() == 1 && all[0].starts_with("Board:") && !sw::autopilot::wake::is_wake(&all[0]), "{all:?}");
    assert!(sw::coordinator::task_news::is_news(&all[0]) && sw::coordinator::task_news::is_news("Board news: P-1 is done."));
    assert!(!sw::autopilot::turn::autopilot_turn(&co));
    assert_eq!(record(&co).i("woke"), woke);
}

/// On autopilot, past the wake of turning on.
fn piloted(w: &World, co: &Co, when: &str) {
    hello(w, co);
    ok(&["autopilot", "on", "--project", "proj", "--goal", "Docs", "--autopilot.every", "none", "--autopilot.gap", "1m", "--autopilot.when", when]);
    keep(w); end_turn(w, co); keep(w); minutes(2); keep(w);
}
#[test]
fn on_autopilot_an_event_its_wake_says_gives_one_message_and_any_other_the_board_s() {
    let w = pilot_world();
    let co = proj(&w);
    piloted(&w, &co, "done stuck");
    let id = its(&w, &co, "Fix the login");
    keep(&w);
    let before = prompts_of(&w, &co).len();
    // Ready: no wake says it (autopilot.approve no).
    ready(&id);
    keep(&w); end_turn(&w, &co); keep(&w); minutes(2); keep(&w);
    assert_eq!((prompts_of(&w, &co).len(), said(&w, &co).len()), (before + 1, 1), "{:?}", prompts_of(&w, &co));
    // Merged: the wake says it, alone.
    merged(&id);
    keep(&w); end_turn(&w, &co); keep(&w); minutes(2); keep(&w); end_turn(&w, &co); keep(&w);
    let all = prompts_of(&w, &co);
    assert!(all.len() == before + 2 && all.last().unwrap().starts_with("Autopilot:") && all.last().unwrap().contains("finished"), "{all:?}");
    // Failed, of a task it may look after no more (it added it outside a wake): the board's.
    let other = its(&w, &co, "Export");
    keep(&w); set(&other, json!({ "stage": "failed" }));
    keep(&w); end_turn(&w, &co); keep(&w); minutes(2); keep(&w);
    assert_eq!(prompts_of(&w, &co).len(), before + 3);
    assert!(said(&w, &co).last().unwrap().contains("(Export) failed"));
}
#[test]
fn autopilot_off_before_its_wake_went_in_nobody_says_the_event() {
    let w = pilot_world();
    let co = proj(&w);
    piloted(&w, &co, "done");
    let id = its(&w, &co, "Fix the login");
    keep(&w);
    busy(&w, &co);
    merged(&id);
    keep(&w);
    assert!(said(&w, &co).is_empty());
    ok(&["autopilot", "off", "--project", "proj"]);
    end_turn(&w, &co); keep(&w); end_turn(&w, &co); keep(&w); keep(&w);
    assert!(said(&w, &co).is_empty(), "{:?}", said(&w, &co));
    assert!(!prompts_of(&w, &co).iter().any(|p| p.contains("finished")));
}
/// herdr as the test's own, but no agent can be started.
struct NoStart(std::rc::Rc<dyn sw::herdr::cli::Fake>);
impl sw::herdr::cli::Fake for NoStart {
    fn run(&self, args: &[String], input: &str) -> sw::herdr::cli::Ran {
        if args.windows(2).any(|a| a[0] == "agent" && a[1] == "start") { return sw::herdr::cli::Ran { status: 1, stdout: String::new(), stderr: format!("{}\n", json!({ "id": "fake", "error": { "code": "failed", "message": "no" } })) }; }
        self.0.run(args, input)
    }
    fn kids(&self, pid: i64) -> Vec<i64> { self.0.kids(pid) }
    fn ask(&self, m: &str, p: &serde_json::Value) -> Result<serde_json::Value, sw::herdr::cli::HerdrError> { self.0.ask(m, p) }
    fn found(&self) -> bool { self.0.found() }
}
#[test]
fn a_coordinator_that_cannot_start_keeps_the_news_and_is_tried_again_at_the_next_event() {
    let w = pilot_world();
    let co = proj(&w); news_on(&co);
    hello(&w, &co);
    let (a, b) = (its(&w, &co, "One"), its(&w, &co, "Two"));
    keep(&w);
    stopped(&w, &co);
    let inner = sw::herdr::cli::fake().unwrap();
    sw::herdr::cli::set_fake(Some(std::rc::Rc::new(NoStart(inner.clone()))));
    ready(&a);
    keep(&w); minutes(1); keep(&w);
    sw::herdr::cli::set_fake(Some(inner));
    let c = sw::coordinator::state::get(&co).unwrap();
    assert!(c.b("error") && c.arr("queue").is_empty() && c.at("news").arr("pending").len() == 1, "{c:?}");
    ready(&b);
    keep(&w); minutes(1); keep(&w);
    let all = said(&w, &co);
    assert!(all.len() == 1 && all[0].contains("(One)") && all[0].contains("(Two)"), "{all:?}");
}
#[test]
fn the_first_task_to_name_a_coordinator_blocked_between_two_looks_is_told() {
    let w = pilot_world();
    let co = proj(&w); news_on(&co);
    w.add("Nobody's");
    hello(&w, &co);
    let id = its(&w, &co, "First");
    set(&id, json!({ "stage": "asks", "kind": "question" }));
    keep(&w); keep(&w);
    let all = said(&w, &co);
    assert!(all.len() == 1 && all[0].contains("(First) needs the human"), "{all:?}");
}
#[test]
fn a_covered_event_its_wake_cannot_say_now_is_the_board_s_and_starts_a_stopped_coordinator_once() {
    for held in ["wakesPerDay", "hours", "needsYou"] {
        let w = pilot_world();
        let co = proj(&w);
        piloted(&w, &co, "done");
        let id = its(&w, &co, "Fix the login");
        keep(&w);
        match held {
            "wakesPerDay" => { ok(&["set", "autopilot.wakesPerDay", "1", "--project-coordinator", "proj"]); }
            "hours" => { let h = if sw::store::settings::pilot_values::awake("00:00-12:00", sw::clock::now()) { "12:00-23:59" } else { "00:00-12:00" }; ok(&["set", "autopilot.hours", h, "--project-coordinator", "proj"]); }
            _ => { sw::autopilot::record::change(&co, |ap, _| { ap.put("needsYou", true); true }).unwrap(); }
        }
        stopped(&w, &co);
        let before = prompts_of(&w, &co).len();
        merged(&id);
        keep(&w); keep(&w);
        assert!(!sw::coordinator::state::get(&co).unwrap().b("stopped"), "{held}: started");
        assert!(said(&w, &co).len() == 1 && said(&w, &co)[0].contains("is merged"), "{held}: {:?} {before}", prompts_of(&w, &co));
        assert!(record(&co).arr("pending").is_empty(), "{held}: the wake says it no more");
        // Free to wake again the next day: the same event is not said twice.
        end_turn(&w, &co); keep(&w); minutes(24 * 60); keep(&w); keep(&w);
        assert!(!prompts_of(&w, &co).iter().any(|p| p.contains("finished")), "{held}: {:?}", prompts_of(&w, &co));
    }
}
#[test]
fn the_first_block_before_the_first_look_at_its_coordinator_is_told_and_what_it_was_given_before_is_not() {
    let w = pilot_world();
    let co = proj(&w); news_on(&co);
    let old = w.add("From before");
    set(&old, json!({ "coordinator": "project:proj", "coordinatorSocket": w.socket, "stage": "failed" }));
    minutes(1);
    // The keeper has looked, and this coordinator was not there yet: it starts, adds and its task blocks before the next.
    keep(&w);
    sw::coordinator::requests::send(&w.root, "hello", false, "", co.clone()).unwrap();
    tick(&w); end_turn(&w, &co);
    let id = its(&w, &co, "First");
    sw::actions::filing::report(&id, sw::actions::filing::Report { state: "blocked".into(), motif: Some("regle-metier".into()), msg: "Which?".into(), own: "agent", ..Default::default() }).unwrap();
    keep(&w); keep(&w);
    let all = said(&w, &co);
    assert!(all.len() == 1 && all[0].contains("(First) needs the human") && !all[0].contains("From before"), "{all:?}");
}
#[test]
fn at_the_quota_the_next_covered_merge_tries_a_failed_start_again() {
    let w = pilot_world();
    let co = proj(&w);
    piloted(&w, &co, "done");
    let (a, b) = (its(&w, &co, "One"), its(&w, &co, "Two"));
    keep(&w);
    ok(&["set", "autopilot.wakesPerDay", "1", "--project-coordinator", "proj"]);
    stopped(&w, &co);
    let inner = sw::herdr::cli::fake().unwrap();
    sw::herdr::cli::set_fake(Some(std::rc::Rc::new(NoStart(inner.clone()))));
    merged(&a);
    keep(&w); minutes(1); keep(&w);
    sw::herdr::cli::set_fake(Some(inner));
    keep(&w); keep(&w);
    assert!(said(&w, &co).is_empty(), "not tried again by itself");
    merged(&b);
    keep(&w); keep(&w); keep(&w);
    let all = said(&w, &co);
    assert!(all.len() == 1 && all[0].contains("(One) is merged") && all[0].contains("(Two) is merged"), "{all:?}");
}
