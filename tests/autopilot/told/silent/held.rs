//! What could not go in to a coordinator whose program cannot be started: which of it a later start carries.
use super::super::{hello, its, keep as news, ready, said};
use super::{end_turn, keep, minutes, pane_of, pilot_world, proj, NoStart};
use crate::common::World;
use serde_json::json;
use sw::json::*;

/// Its program is gone and cannot be started, until it can again (`up`).
fn down(w: &World, co: &sw::coordinator::co::Co) -> std::rc::Rc<NoStart> {
    let pane = pane_of(co);
    w.patch(|s| { for p in s["panes"].as_array_mut().unwrap() { if p.s("pane_id") == pane { p["agent"] = json!(null); } } });
    let no = std::rc::Rc::new(NoStart(sw::herdr::cli::fake().unwrap(), Default::default()));
    sw::herdr::cli::set_fake(Some(no.clone()));
    no
}
fn up(no: &NoStart) { sw::herdr::cli::set_fake(Some(no.0.clone())); }
#[test]
fn a_restart_for_one_event_does_not_carry_one_of_a_task_that_waits_for_you() {
    let w = pilot_world();
    let co = proj(&w); crate::common::pilot::news_on(&co);
    hello(&w, &co);
    let (a, b) = (its(&w, &co, "Needs a key"), its(&w, &co, "Ready to merge"));
    news(&w);
    keep(&w);
    let no = down(&w, &co);
    sw::actions::filing::report(&a, sw::actions::filing::Report { state: "blocked".into(), motif: Some("acces".into()), msg: "The key?".into(), own: "agent", ..Default::default() }).unwrap_or_else(|e| panic!("{}", e.msg));
    ready(&b);
    news(&w); keep(&w);
    up(&no);
    minutes(15); keep(&w);
    let all = said(&w, &co);
    assert!(all.last().unwrap().contains("(Ready to merge)") && !all.iter().any(|p| p.contains("(Needs a key)")), "{all:?}");
    // Never given yet: told once, for the first time, to the program that runs now.
    end_turn(&w, &co); keep(&w); keep(&w);
    let all = said(&w, &co);
    assert_eq!(all.iter().filter(|p| p.contains("(Needs a key)")).count(), 1, "{all:?}");
}
#[test]
fn new_events_do_not_start_it_again_for_what_had_its_two_reminders() {
    let w = pilot_world();
    let co = proj(&w); crate::common::pilot::news_on(&co);
    hello(&w, &co);
    let ids: Vec<String> = ["Old", "B", "C", "D"].iter().map(|t| its(&w, &co, t)).collect();
    news(&w);
    keep(&w);
    let no = down(&w, &co);
    ready(&ids[0]);
    news(&w); keep(&w);
    for _ in 0..2 { minutes(16); keep(&w); keep(&w); }
    for id in &ids[1..3] { minutes(1); ready(id); keep(&w); keep(&w); }
    up(&no);
    minutes(1); ready(&ids[3]); keep(&w); keep(&w);
    let all = said(&w, &co);
    assert!(all.iter().any(|p| p.contains("(D)")) && !all[0].contains("(Old)"), "{all:?}");
    end_turn(&w, &co); keep(&w); end_turn(&w, &co); keep(&w);
    // Never given yet: told once, for the first time, to the program that runs now.
    minutes(16); keep(&w); keep(&w);
    assert_eq!(said(&w, &co).iter().filter(|p| p.contains("(Old)")).count(), 1, "{:?}", said(&w, &co));
}
#[test]
fn a_retry_with_a_new_event_is_none_of_the_two() {
    let w = pilot_world();
    let co = proj(&w); crate::common::pilot::news_on(&co);
    hello(&w, &co);
    let ids: Vec<String> = ["Old", "B", "C", "D"].iter().map(|t| its(&w, &co, t)).collect();
    news(&w);
    keep(&w);
    let no = down(&w, &co);
    for id in &ids[..3] { ready(id); news(&w); keep(&w); minutes(1); }
    up(&no);
    ready(&ids[3]); keep(&w); keep(&w);
    let all = said(&w, &co);
    assert!(all[0].contains("(D)") && all[0].contains("(C)") && all[0].contains("(Old)"), "{all:?}");
}
