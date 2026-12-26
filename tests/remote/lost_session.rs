//! A queued task whose herdr session does not exist (any more): it goes to the one session that runs, once, within
//! `board.agents`; one of a session that is only stopped, or that has a space, an agent or a worktree, stays where it is.
use crate::common;
use common::*;
use serde_json::{json, Value};
use std::os::unix::net::UnixListener;
use std::path::Path;
use sw::json::*;

/// What such a task says.
mod said;

pub const MIN: i64 = 60_000;
pub fn housekeep(w: &World) { sw::housekeeping::housekeeping(&w.socket, sw::housekeeping::Force::Yes); }
pub fn door(what: &str, req: Value) -> Value { sw::remote::door(what, &req).unwrap_or_else(|e| json!({ "ok": false, "msg": e.msg })) }
/// The socket of herdr's default session here (no name), or of the session `name`: a path, nothing is made.
pub fn socket_of(w: &World, name: &str) -> String { let d = w.base.join("home/.config/herdr"); if name.is_empty() { d.join("herdr.sock") } else { d.join("sessions").join(name).join("herdr.sock") }.display().to_string() }
/// A herdr session that runs: its socket is there while the answer is kept.
pub fn runs(socket: &str) -> UnixListener { std::fs::create_dir_all(Path::new(socket).parent().unwrap()).unwrap(); let _ = std::fs::remove_file(socket); UnixListener::bind(socket).unwrap() }
/// The task as another herdr session queued it, at `stage`.
pub fn queued_in(id: &str, socket: &str, stage: &str) { sw::store::tasks::set(id, json!({ "stage": stage, "queuedAt": sw::clock::now(), "link": { "socket": socket }, "agent": "claude", "app": "claude" })).unwrap(); }
fn at(id: &str) -> (String, String) { let t = task(id); (t.t("stage"), t.at("link").t("socket")) }
/// Looked at, and again after `ms`.
fn passes(w: &World, ms: i64) { housekeep(w); sw::clock::advance(ms); housekeep(w); }

#[test]
fn a_task_sent_from_another_machine_that_names_no_session_goes_to_the_one_that_runs() {
    let w = world();
    w.script(json!({ "worker": [{ "status": "working" }, { "status": "working" }] }));
    let (id, named, plain) = (w.add("From the Mac"), w.add("Named"), w.add("Default runs"));
    let agents = socket_of(&w, "agents");
    let _up = runs(&agents);
    unsafe { std::env::remove_var("HERDR_SOCKET_PATH") }
    assert_eq!(door("do", json!({ "action": "delegate", "id": id, "settings": {}, "from": "MacBook" })).at("ok"), &json!(true));
    assert_eq!(task(&id).at("link").s("socket"), agents);
    assert_eq!(settle(&id).s("stage"), "working");
    // A session that is named is that one, whether it runs or not; and the default one is, while it runs.
    unsafe { std::env::set_var("HERDR_SESSION", "other") }
    assert_eq!(sw::herdr::cli::current_socket(), socket_of(&w, "other"));
    door("do", json!({ "action": "delegate", "id": named }));
    assert_eq!(at(&named), ("queued".into(), socket_of(&w, "other")), "not started where no herdr runs");
    unsafe { std::env::remove_var("HERDR_SESSION") }
    let _default = runs(&socket_of(&w, ""));
    door("do", json!({ "action": "delegate", "id": plain }));
    assert_eq!(task(&plain).at("link").s("socket"), socket_of(&w, ""));
}

#[test]
fn a_queued_task_of_a_session_that_does_not_exist_goes_to_the_one_that_runs_and_starts_once() {
    let w = world();
    w.script(json!({ "worker": [{ "status": "working" }] }));
    let id = w.add("Left behind");
    queued_in(&id, &socket_of(&w, ""), "queued");
    let since = task(&id).i("queuedAt");
    passes(&w, 9 * MIN);
    assert_eq!(at(&id), ("queued".into(), socket_of(&w, "")), "it may come back: not yet");
    sw::clock::advance(2 * MIN);
    housekeep(&w); housekeep(&w);
    let t = settle(&id);
    assert_eq!(at(&id), ("working".into(), w.socket.clone()));
    assert_eq!((t.i("queuedAt"), t.has("sessionGoneAt"), starts(&w).len()), (since, false, 1));
}

#[test]
fn a_task_that_waits_for_others_goes_there_too_waiting_on_and_starts_by_itself_once_they_are_done() {
    let w = world();
    w.script(json!({ "worker": [{ "status": "working" }] }));
    let (dep, id) = (w.add("First"), w.add("Second"));
    queued_in(&id, &socket_of(&w, ""), "after");
    sw::store::tasks::set(&id, json!({ "after": [dep], "afterLeft": [dep] })).unwrap();
    passes(&w, 11 * MIN); housekeep(&w);
    assert_eq!(at(&id), ("after".into(), w.socket.clone()));
    assert!(starts(&w).is_empty());
    sw::store::tasks::set(&dep, json!({ "stage": "done" })).unwrap();
    housekeep(&w);
    assert_eq!((settle(&id).s("stage"), starts(&w).len()), ("working", 1));
}

#[test]
fn a_session_only_stopped_keeps_its_tasks_and_they_start_there_when_it_is_back() {
    let w = world();
    w.script(json!({ "worker": [{ "status": "working" }] }));
    let two = socket_of(&w, "two");
    let id = w.add("Its own session");
    queued_in(&id, &two, "queued");
    // Stopped: herdr takes its socket away and keeps what it had open, for its next start.
    std::fs::create_dir_all(Path::new(&two).parent().unwrap()).unwrap();
    std::fs::write(Path::new(&two).with_file_name("session.json"), "{}").unwrap();
    passes(&w, 3 * 24 * 60 * MIN);
    assert_eq!(at(&id), ("queued".into(), two.clone()));
    assert_eq!(sw::shown::queue::words(&row(&id)), "herdr session two is not running");
    let _up = runs(&two);
    sw::housekeeping::housekeeping(&two, sw::housekeeping::Force::Yes);
    assert_eq!((settle(&id).s("stage"), at(&id).1, starts(&w).len()), ("working", two, 1));
}

#[test]
fn a_session_back_within_ten_minutes_keeps_its_task_and_the_time_counts_afresh() {
    let w = world();
    let two = socket_of(&w, "two"); // stopped with nothing open: herdr keeps nothing of it
    let id = w.add("Restarted");
    queued_in(&id, &two, "queued");
    passes(&w, 6 * MIN);
    let up = runs(&two);
    housekeep(&w);
    drop(up); std::fs::remove_file(&two).unwrap();
    passes(&w, 6 * MIN);
    assert_eq!(at(&id), ("queued".into(), two.clone()), "gone for 6 minutes, twice: never 10 in a row");
    sw::clock::advance(5 * MIN); housekeep(&w);
    assert_eq!(task(&id).at("link").s("socket"), w.socket);
}

#[test]
fn two_passes_at_once_take_it_over_and_start_it_once() {
    let w = world();
    let ids: Vec<String> = (0..4).map(|n| w.add(&format!("Left {n}"))).collect();
    for id in &ids { queued_in(id, &socket_of(&w, ""), "queued"); sw::clock::advance(1); }
    housekeep(&w);
    sw::clock::advance(11 * MIN);
    let (now, gate) = (sw::clock::now(), std::sync::Barrier::new(2));
    let every = sw::store::tasks::all(); // both read before either changed anything
    let started: Vec<String> = std::thread::scope(|s| {
        let one = || { sw::clock::set(Some(now)); gate.wait(); sw::flow::lost_session::pass(&every, &w.socket); sw::actions::start::start_queued(&w.socket) };
        let (a, b) = (s.spawn(one), s.spawn(one));
        [a.join().unwrap(), b.join().unwrap()].concat()
    });
    let mut each = started.clone(); each.sort(); each.dedup();
    assert_eq!((started.len(), each.len()), (4, 4), "{started:?}");
    for id in &ids { assert_eq!(at(id), ("starting".into(), w.socket.clone())); }
}

#[test]
fn with_every_slot_taken_it_waits_its_turn_there() {
    let w = world_with(Opts { repo: true, settings: json!({ "board.agents": 1 }), ..Default::default() });
    w.script(json!({ "worker": [{ "status": "working" }, { "status": "working" }] }));
    let (id, busy) = (w.add("Left behind"), w.add("At work"));
    queued_in(&id, &socket_of(&w, ""), "queued");
    delegate(&busy); settle(&busy);
    passes(&w, 11 * MIN); housekeep(&w);
    assert_eq!(at(&id), ("queued".into(), w.socket.clone()));
    assert_eq!(sw::shown::queue::words(&row(&id)), "waiting for a free slot, Q#1");
    assert_eq!(starts(&w).len(), 1);
    sw::actions::talk::stop(&busy).unwrap();
    housekeep(&w);
    assert_eq!((settle(&id).s("stage"), starts(&w).len()), ("working", 2));
}

#[test]
fn a_task_with_a_space_an_agent_or_a_worktree_is_never_moved() {
    let w = world();
    let gone = socket_of(&w, "");
    for (k, v) in [("link", json!({ "socket": gone, "workspace": "w9" })), ("link", json!({ "socket": gone, "pane": "w9:p1" })), ("worktree", json!("/tmp/x")), ("startedAgentAt", json!(5)), ("startedOnce", json!(true))] {
        let id = w.add(k);
        queued_in(&id, &gone, "queued");
        sw::store::tasks::set(&id, json!({ k: v })).unwrap();
        let was = task(&id);
        passes(&w, 60 * MIN); housekeep(&w);
        assert_eq!(task(&id), was, "{k}");
        assert_eq!(sw::shown::queue::words(&row(&id)), "herdr session default is not running");
    }
}

#[test]
fn attempts_that_wait_for_a_slot_go_with_their_task_and_none_goes_once_one_has_started() {
    let w = world_with(Opts { repo: true, settings: json!({ "board.agents": 1 }), ..Default::default() });
    w.script(json!({ "worker": [{ "status": "working" }] }));
    let busy = w.add("At work");
    delegate(&busy); settle(&busy);
    let gone = socket_of(&w, "");
    let ids: Vec<String> = ["All wait", "One started", "One starts"].iter().map(|t| { let id = w.add(t); delegate_with(&id, json!({ "attempts.by": 2 })); id }).collect();
    for id in &ids {
        assert_eq!((task(id).s("stage"), kids(id).len()), ("attempts", 2));
        for x in [id.clone()].into_iter().chain(kids(id).iter().map(|k| k.t("id"))) { sw::store::tasks::patch(&x, |t| { t.put("link", json!({ "socket": gone })); }).unwrap(); }
    }
    sw::store::tasks::patch(kids(&ids[1])[0].s("id"), |t| { t.obj_mut("link").put("workspace", "w9"); }).unwrap();
    sw::store::tasks::set(kids(&ids[2])[0].s("id"), json!({ "stage": "starting" })).unwrap();
    passes(&w, 11 * MIN); housekeep(&w);
    let of = |id: &str| -> Vec<String> { std::iter::once(task(id)).chain(kids(id)).map(|t| t.at("link").t("socket")).collect() };
    assert_eq!(of(&ids[0]), vec![w.socket.clone(); 3]);
    assert_eq!((of(&ids[1]), of(&ids[2])), (vec![gone.clone(); 3], vec![gone; 3]));
}
