//! The event of 8 in the morning in Paris (`choix à relire`): once a day, for the choices that waited at 8.
use super::{morning, put, utc, world_told};
use crate::common;
use common::pilot::ok;
use common::*;
use serde_json::{json, Value};

#[test]
fn an_empty_list_at_8_tells_nothing_that_day_and_a_list_tells_once_whatever_restarts() {
    let w = world_told();
    let id = w.add("Choosing");
    assert!(morning(&w, utc(2026, 11, 24, 7, 0, 0)).is_empty());
    put(&id, 1, utc(2026, 11, 24, 9, 0, 0), Value::Null);
    put(&id, 2, utc(2026, 11, 24, 9, 0, 0), Value::Null);
    assert!(morning(&w, utc(2026, 11, 24, 10, 0, 0)).is_empty(), "empty at 8: nothing later that day either");
    assert!(morning(&w, utc(2026, 11, 25, 6, 59, 59)).is_empty());
    let told = morning(&w, utc(2026, 11, 25, 7, 0, 0));
    assert_eq!(told, vec![vec!["HERDR_PROJECTS_ID=".to_string(), "HERDR_PROJECTS_TITLE=2 choix à relire : herdr-projects choix".into(), "HERDR_PROJECTS_EVENT=choix à relire".into(), "HERDR_PROJECTS_COUNT=2".into()]]);
    // Nothing is kept in memory: what a keeper started anew knows is what is on disk, and it was told.
    for (h, m) in [(7, 0), (7, 1), (12, 0), (22, 59)] { assert!(morning(&w, utc(2026, 11, 25, h, m, 0)).is_empty(), "{h}:{m}"); }
    // The next day's 8 o'clock (not its midnight): again, while nobody reread them.
    assert!(morning(&w, utc(2026, 11, 25, 23, 30, 0)).is_empty());
    assert_eq!(morning(&w, utc(2026, 11, 26, 7, 0, 0)).len(), 1);
    ok(&["choix", "ok", &id, "1"]); ok(&["choix", "ok", &id, "2"]);
    assert!(morning(&w, utc(2026, 11, 27, 7, 0, 0)).is_empty());
}

#[test]
fn it_is_8_in_paris_whatever_the_machines_zone_summer_and_winter_and_on_the_days_the_clocks_change() {
    let w = world_told();
    let id = w.add("Choosing");
    put(&id, 1, 0, Value::Null);
    // (the day, 8:00 in Paris in UTC): winter time from 25 October 2026, summer time from 28 March 2027.
    for (y, m, d, h) in [(2026, 7, 14, 6), (2026, 10, 24, 6), (2026, 10, 25, 7), (2026, 10, 26, 7), (2027, 3, 27, 7), (2027, 3, 28, 6), (2027, 3, 29, 6)] {
        assert!(morning(&w, utc(y, m, d, h, 0, 0) - 1).is_empty(), "{y}-{m}-{d}: too soon");
        assert_eq!(morning(&w, utc(y, m, d, h, 0, 0)).len(), 1, "{y}-{m}-{d}");
        assert!(morning(&w, utc(y, m, d, h + 1, 0, 0)).is_empty(), "{y}-{m}-{d}: twice");
    }
}

#[test]
fn with_no_command_nothing_runs_and_the_bell_rings_once_on_an_open_board() {
    use sw::board::update::{update, Effect, Event};
    let w = world_with(Opts { repo: true, settings: json!({ "board.notify": "bell" }), ..Default::default() });
    let id = w.add("Choosing");
    put(&id, 1, 0, Value::Null);
    sw::clock::set(Some(utc(2026, 11, 24, 6, 0, 0)));
    let mut b = common::board::open(&w.root, 40);
    let mut rings = || { let d = sw::board::data::load(&sw::board::data::Wants { cwd: w.root.display().to_string(), ..Default::default() }); update(&mut b.s, Event::Loaded(Box::new(d))).iter().filter(|e| matches!(e, Effect::Bell)).count() };
    assert_eq!(rings(), 0);
    assert!(morning(&w, utc(2026, 11, 24, 7, 0, 0)).is_empty());
    assert_eq!((rings(), rings()), (1, 0));
    sw::store::settings::change::set_value("board.notify", &json!("none"), &sw::store::settings::lookup::Scope::you()).unwrap();
    assert!(morning(&w, utc(2026, 11, 25, 7, 0, 0)).is_empty());
    assert_eq!(rings(), 0);
}

#[test]
fn at_8_the_ticks_of_two_herdr_sessions_tell_once() {
    let w = world_told();
    let id = w.add("Choosing");
    put(&id, 1, 0, Value::Null);
    let other = w.base.join("b.sock");
    let _l = std::os::unix::net::UnixListener::bind(&other).unwrap();
    sw::clock::set(Some(utc(2026, 11, 24, 7, 0, 0)));
    sw::herdr::cli::as_session(&other.display().to_string(), || sw::keeper::tick_once(&w.socket, false));
    sw::herdr::cli::as_session(&w.socket, || sw::keeper::tick_once(&other.display().to_string(), false));
    let n = std::cell::Cell::new(0);
    sw::runner::drain_jobs(&|job, _, extra| if job == "notify" && extra.iter().any(|e| e == "HERDR_PROJECTS_EVENT=choix à relire") { n.set(n.get() + 1); });
    assert_eq!(n.get(), 1);
}

#[test]
fn a_keeper_back_after_8_tells_once_the_list_it_finds_and_nothing_when_it_is_empty() {
    let w = world_told();
    let id = w.add("Choosing");
    put(&id, 1, utc(2026, 11, 24, 6, 0, 0), Value::Null);
    sw::clock::set(Some(utc(2026, 11, 24, 7, 30, 0)));
    ok(&["choix", "ok", &id, "1"]);
    assert!(morning(&w, utc(2026, 11, 24, 9, 0, 0)).is_empty(), "nothing left to reread");
    for n in 2..=3 { put(&id, n, utc(2026, 11, 25, 7, 30, 0), Value::Null); }
    let told = morning(&w, utc(2026, 11, 25, 9, 0, 0));
    assert!(told.len() == 1 && told[0][3] == "HERDR_PROJECTS_COUNT=2", "{told:?}");
    assert!(morning(&w, utc(2026, 11, 25, 9, 1, 0)).is_empty());
}
