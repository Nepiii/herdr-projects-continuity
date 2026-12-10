//! The board's message to a coordinator (coordinator/task_news.rs): one when a task that names it becomes ready to
//! approve, needs the human, fails or is done; told once, held while it is mid-turn, never for a task that names no
//! coordinator; and its rules say not to wait or poll. (Started by it, and on autopilot: told.rs.)
use crate::common;
use common::pilot::*;
use common::*;
use serde_json::json;
use sw::coordinator::co::Co;
use sw::json::*;

fn news(w: &World) { sw::coordinator::task_news::news_tick(&w.socket, &sw::autopilot::limits::board_tasks()); tick(w); }
fn last_prompt(w: &World, co: &Co) -> String { prompts_of(w, co).last().cloned().unwrap_or_default() }
/// The task names this project's coordinator.
fn named(id: &str) { sw::store::tasks::set(id, json!({ "coordinator": "project:proj" })).unwrap(); }
fn stage(id: &str, s: &str) { sw::store::tasks::set(id, json!({ "stage": s })).unwrap(); }

#[test]
fn a_coordinator_hears_once_when_a_task_of_its_project_becomes_ready_and_not_while_it_is_mid_turn() {
    let w = pilot_world();
    let co = proj(&w); news_on(&co);
    let id = w.add("Fix the login"); named(&id);
    // Its program runs: the human said hello, and its turn ended.
    sw::coordinator::requests::send(&w.root, "hello", false, "", co.clone()).unwrap();
    tick(&w); tick(&w); end_turn(&w, &co); tick(&w);
    assert_eq!(prompts_of(&w, &co).len(), 1, "{:?}", prompts_of(&w, &co));
    // The first look only takes note: a task that already waits is no news.
    let waits = w.add("Old one"); named(&waits); stage(&waits, "approval");
    news(&w);
    assert_eq!(prompts_of(&w, &co).len(), 1);
    // The task becomes ready to approve: one message, with its tag and its title.
    stage(&id, "approval");
    news(&w);
    assert_eq!(prompts_of(&w, &co).len(), 2, "{:?}", prompts_of(&w, &co));
    let said = last_prompt(&w, &co);
    let tag = sw::store::keys::say_id(&id, &sw::store::keys::repo_keys());
    assert!(said.starts_with("Board:") && said.contains(&format!("{tag} (Fix the login) is ready to approve")), "{said}");
    // The board's words, not the human's: what the human last said stays theirs.
    assert_eq!(sw::coordinator::state::get(&co).unwrap().s("last"), "hello");
    // Told once.
    end_turn(&w, &co); news(&w); news(&w);
    assert_eq!(prompts_of(&w, &co).len(), 2);
    // Mid-turn, nothing goes in; the news waits for the end of that turn, with what came meanwhile.
    busy(&w, &co);
    let other = w.add("Export"); named(&other);
    stage(&id, "done"); stage(&other, "failed");
    news(&w);
    assert_eq!(prompts_of(&w, &co).len(), 2);
    end_turn(&w, &co); news(&w);
    assert_eq!(prompts_of(&w, &co).len(), 3, "{:?}", prompts_of(&w, &co));
    let said = last_prompt(&w, &co);
    assert!(said.contains("(Fix the login) is done") && said.contains("(Export) failed"), "{said}");
    // A task of its repo that names no coordinator is not its news.
    let yours = w.add("Yours");
    end_turn(&w, &co); news(&w);
    stage(&yours, "approval"); news(&w);
    assert_eq!(prompts_of(&w, &co).len(), 3, "{:?}", prompts_of(&w, &co));
}

#[test]
fn a_coordinators_rules_say_not_to_wait_or_poll() {
    let w = pilot_world();
    let rules = sw::coordinator::rules::rules_of(&proj(&w), "/bin/board");
    assert!(rules.contains("Never wait for a task") && rules.contains("end your turn") && rules.contains("Board:"), "{rules}");
}

#[test]
fn one_message_names_every_task() {
    let items: Vec<String> = (1..=11).map(|n| format!("P-{n} is done")).collect();
    let eleven = sw::coordinator::task_news::text_of(&items);
    assert!(eleven.ends_with("P-10 is done; P-11 is done."), "{eleven}");
}

#[test]
fn the_main_coordinator_hears_of_the_tasks_it_added_and_not_of_yours() {
    let w = pilot_world();
    let co = Co::top(&w.socket); news_on(&co);
    sw::coordinator::requests::send(&w.root, "hello", false, "", co.clone()).unwrap();
    tick(&w); tick(&w); end_turn(&w, &co); tick(&w);
    assert_eq!(prompts_of(&w, &co).len(), 1, "{:?}", prompts_of(&w, &co));
    // It adds one from its own pane; you add another.
    in_pane(&w, &pane_of(&co));
    let root = w.root.display().to_string();
    ok(&["add", "Its own", "--repo", &root]);
    in_pane(&w, "");
    let yours = w.add("Yours");
    let its = sw::store::tasks::list(Default::default()).into_iter().find(|t| t.s("title") == "Its own").unwrap().t("id");
    news(&w);
    stage(&its, "approval"); stage(&yours, "approval");
    news(&w);
    assert_eq!(prompts_of(&w, &co).len(), 2, "{:?}", prompts_of(&w, &co));
    let said = last_prompt(&w, &co);
    assert!(said.contains("(Its own) is ready to approve") && !said.contains("Yours"), "{said}");
}

#[test]
fn news_after_the_rules_changed_still_reads_as_the_boards_own() {
    let w = pilot_world();
    let co = proj(&w); news_on(&co);
    let id = w.add("Fix the login"); named(&id);
    sw::coordinator::requests::send(&w.root, "hello", false, "", co.clone()).unwrap();
    tick(&w); tick(&w); end_turn(&w, &co); tick(&w);
    news(&w);
    // A newer board: its rules changed since its program started, so the next message carries the line that says so.
    sw::coordinator::state::change(&co, |c| { c.put("rulesHash", "older"); true }).unwrap();
    stage(&id, "approval");
    news(&w);
    let said = last_prompt(&w, &co);
    assert!(said.starts_with("Board:") && said.contains("standing rules"), "{said}");
    assert!(sw::coordinator::task_news::is_news(&said));
}

#[test]
fn a_dropped_task_is_news_with_its_reason() {
    let w = pilot_world();
    let co = proj(&w); news_on(&co);
    let id = w.add("Fix the login"); named(&id);
    sw::coordinator::requests::send(&w.root, "hello", false, "", co.clone()).unwrap();
    tick(&w); tick(&w); end_turn(&w, &co); tick(&w);
    news(&w);
    // Dropped by its agent, it waits for the human; ended, it is done.
    sw::store::tasks::set(&id, json!({ "stage": "asks", "kind": "question", "msg": "Dropped: Not reproduced", "dropped": { "at": 1, "msg": "Not reproduced" } })).unwrap();
    news(&w);
    let said = last_prompt(&w, &co);
    assert!(said.contains("(Fix the login) was dropped: Not reproduced; it waits for the human to end it"), "{said}");
    sw::store::tasks::set(&id, json!({ "stage": "done" })).unwrap();
    news(&w);
    let said = last_prompt(&w, &co);
    assert!(said.contains("(Fix the login) was dropped: Not reproduced") && !said.contains("waits for the human"), "{said}");
}

#[test]
fn a_task_that_waits_for_someone_else_is_news_too() {
    let w = pilot_world();
    let co = proj(&w); news_on(&co);
    w.script(json!({ "worker": [{ "status": "working" }] }));
    let id = w.add("Export for the client"); named(&id);
    sw::coordinator::requests::send(&w.root, "hello", false, "", co.clone()).unwrap();
    tick(&w); tick(&w); end_turn(&w, &co); tick(&w);
    news(&w);
    sw::actions::filing::report(&id, sw::actions::filing::Report { state: "blocked".into(), motif: Some("message-tiers".into()), kind: "other".into(), msg: "Waits for Alex".into(), own: "agent", ..Default::default() }).unwrap();
    assert_eq!((task(&id).s("stage"), task(&id).s("kind")), ("asks", "other"));
    news(&w); news(&w);
    assert_eq!(prompts_of(&w, &co).len(), 2, "{:?}", prompts_of(&w, &co));
    let said = last_prompt(&w, &co);
    assert!(said.contains("(Export for the client) waits for someone else"), "{said}");
}

/// herdr as the test's own, but its first `agent get` times out.
struct Flaky { inner: std::rc::Rc<dyn sw::herdr::cli::Fake>, failed: std::cell::Cell<bool> }
impl sw::herdr::cli::Fake for Flaky {
    fn run(&self, args: &[String], input: &str) -> sw::herdr::cli::Ran {
        if args.iter().any(|a| a == "agent") && args.iter().any(|a| a == "get") && !self.failed.get() {
            self.failed.set(true);
            return sw::herdr::cli::Ran { status: 1, stdout: String::new(), stderr: format!("{}\n", json!({ "id": "fake", "error": { "code": "timeout", "message": "timed out" } })) };
        }
        self.inner.run(args, input)
    }
    fn kids(&self, pid: i64) -> Vec<i64> { self.inner.kids(pid) }
    fn ask(&self, m: &str, p: &serde_json::Value) -> Result<serde_json::Value, sw::herdr::cli::HerdrError> { self.inner.ask(m, p) }
    fn found(&self) -> bool { self.inner.found() }
}

#[test]
fn news_survives_one_failed_look_at_herdr() {
    let w = pilot_world();
    let co = proj(&w); news_on(&co);
    let id = w.add("Fix the login"); named(&id);
    sw::coordinator::requests::send(&w.root, "hello", false, "", co.clone()).unwrap();
    tick(&w); tick(&w); end_turn(&w, &co); tick(&w);
    news(&w);
    stage(&id, "approval");
    let inner = sw::herdr::cli::fake().unwrap();
    sw::herdr::cli::set_fake(Some(std::rc::Rc::new(Flaky { inner: inner.clone(), failed: std::cell::Cell::new(false) })));
    sw::coordinator::task_news::news_tick(&w.socket, &sw::autopilot::limits::board_tasks());
    assert_eq!(sw::coordinator::state::get(&co).unwrap().at("news").arr("pending").len(), 1, "kept for the next look");
    sw::herdr::cli::set_fake(Some(inner));
    news(&w); news(&w);
    assert_eq!(prompts_of(&w, &co).len(), 2, "{:?}", prompts_of(&w, &co));
    assert!(last_prompt(&w, &co).contains("is ready to approve"));
}

/// Announcements, reminders and what waits for you, as one family: the known cases and random runs.
mod told_all;
