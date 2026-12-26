//! What a queued task says when no agent can start in its herdr session: the real reason, never "waiting for a free
//! slot", on its row, in `list`, in `details` and to whoever starts it; and how you settle it yourself.
use crate::common;
use super::{door, housekeep, queued_in, runs, socket_of, MIN};
use common::*;
use serde_json::json;
use sw::cli::{flags::parse, tasks::command};
use sw::json::*;

fn run(a: &[&str]) -> Result<String, String> { command(a[0], &parse(&a.iter().map(|s| s.to_string()).collect::<Vec<_>>())).map(|x| x.1).map_err(|e| e.msg) }
fn here_is(socket: &str) { unsafe { std::env::set_var("HERDR_SOCKET_PATH", socket) } }
fn said_everywhere(id: &str, why: &str) {
    let r = row(id);
    assert_eq!((sw::shown::queue::words(&r).as_str(), sw::shown::queue::tag(&r).as_str()), (why, ""));
    assert_eq!(sw::shown::states::standing(&sw::shown::states::as_row(&r)), why);
    assert!(sw::shown::row_says::sentence(&sw::shown::states::as_row(&r)).text().eq_ignore_ascii_case(why));
    let d = sw::actions::finish_line::details(id).unwrap();
    assert_eq!(d.at("queue"), &json!({ "place": null, "words": why }));
    let list = run(&["list", "--here"]).unwrap();
    assert!(list.contains(&format!("· {why}")) && !list.to_lowercase().contains("free slot"), "{list}");
    assert!(!run(&["list", "--here", "--json"]).unwrap().to_lowercase().contains("free slot"));
    assert_eq!(sw::flow::sidebar_entry::entry_of(&r, "", sw::clock::now()).place, if r.s("stage") == "after" { why } else { "herdr session not running" });
}

#[test]
fn with_no_session_running_it_says_so_and_starts_nothing() {
    let w = world();
    let id = w.add("Nobody home");
    std::fs::remove_file(&w.socket).unwrap();
    here_is(&socket_of(&w, ""));
    assert_eq!(run(&["delegate", &id]).unwrap(), format!("{id}: delegated, it waits: no herdr session is running"));
    assert_eq!(task(&id).s("stage"), "queued");
    said_everywhere(&id, "no herdr session is running");
    let far = w.add("From afar");
    assert_eq!(door("do", json!({ "action": "delegate", "id": far })).s("msg"), format!("{far}: it waits: no herdr session is running"));
}

#[test]
fn with_several_running_it_names_them_and_goes_where_you_delegate_it() {
    let w = world();
    w.script(json!({ "worker": [{ "status": "working" }] }));
    let (one, two) = (socket_of(&w, "one"), socket_of(&w, "two"));
    let _up = (runs(&one), runs(&two));
    std::fs::remove_file(&w.socket).unwrap();
    here_is(&one);
    let id = w.add("Which one");
    queued_in(&id, &socket_of(&w, ""), "queued");
    let pass = || sw::housekeeping::housekeeping(&one, sw::housekeeping::Force::Yes);
    pass(); sw::clock::advance(60 * MIN); pass();
    assert_eq!(task(&id).at("link").s("socket"), socket_of(&w, ""), "not the board's to choose");
    said_everywhere(&id, "herdr session default is gone and several run (one, two): stop this task, then delegate it in one of them");
    run(&["stop", &id]).unwrap();
    here_is(&two);
    run(&["delegate", &id]).unwrap();
    assert_eq!((settle(&id).s("stage"), task(&id).at("link").s("socket")), ("working", two.as_str()));
}

#[test]
fn a_task_that_waits_for_others_says_both_and_a_task_with_a_worktree_is_still_refused_elsewhere() {
    let w = world();
    let (dep, id, kept) = (w.add("First"), w.add("Second"), w.add("Has work"));
    queued_in(&id, &socket_of(&w, ""), "after");
    sw::store::tasks::set(&id, json!({ "after": [dep], "afterLeft": [dep] })).unwrap();
    assert_eq!(sw::shown::queue::words(&row(&id)), "queued after PRJ-1 · herdr session default is not running");
    sw::store::tasks::set(&dep, json!({ "stage": "done" })).unwrap();
    assert_eq!(sw::shown::queue::words(&row(&id)), "herdr session default is not running");
    sw::store::tasks::set(&kept, json!({ "stage": "stopped", "worktree": "/tmp/x", "link": { "socket": socket_of(&w, "") } })).unwrap();
    assert!(run(&["delegate", &kept]).unwrap_err().contains("lives in another herdr session"));
    housekeep(&w);
}

#[test]
fn a_wait_that_is_over_where_no_session_runs_never_says_it_waits_for_a_free_slot() {
    let w = world();
    let (dep, id) = (w.add("First"), w.add("Second"));
    run(&["delegate", &id, "--after", &dep]).unwrap();
    std::fs::remove_file(&w.socket).unwrap();
    let why = "herdr session default is not running"; // one that herdr kept: only stopped
    std::fs::write(std::path::Path::new(&w.socket).with_file_name("session.json"), "{}").unwrap();
    let both = format!("queued after PRJ-1 · {why}");
    let msgs = || (row(&id).t("note"), sw::actions::finish_line::details(&id).unwrap().at("task").t("msg"));
    assert_eq!(msgs(), (both.clone(), both.clone()));
    let again = run(&["delegate", &id]).unwrap_err();
    assert!(again.starts_with(&format!("PRJ-2 is still {both}: it starts by itself once that is done.")), "{again}");
    sw::store::tasks::set(&dep, json!({ "stage": "done" })).unwrap();
    assert_eq!(msgs(), (why.into(), why.into()));
    said_everywhere(&id, why);
    let again = run(&["delegate", &id]).unwrap_err();
    assert!(again.starts_with(&format!("PRJ-2 waits: {why}. To start it")), "{again}");
    assert_eq!(sw::after::waiting_words(&row(&id)), Some(format!("waits: {why}")));
    let other = w.add("Third");
    assert_eq!(run(&["after", &id, &dep]).unwrap(), format!("{id}: everything it waits for (PRJ-1) is done, but it cannot start: {why}"));
    run(&["delegate", &id, "--after", &other]).unwrap_err(); // queued already
    run(&["after", &id, &other]).unwrap();
    assert_eq!(run(&["after", &id, "--clear"]).unwrap(), format!("{id}: waits for nothing, but it cannot start: {why}"));
    run(&["after", &id, &other]).unwrap();
    sw::store::tasks::set(&other, json!({ "stage": "done" })).unwrap();
    // Its session is back, before any pass has looked: then a slot is what it waits for.
    let _up = runs(&w.socket);
    assert_eq!(sw::after::waiting_words(&row(&id)), Some("is waiting for a free slot".into()));
    let again = run(&["delegate", &id]).unwrap_err();
    assert!(again.starts_with("PRJ-2 is waiting for a free slot. To start it"), "{again}");
}

#[test]
fn a_socket_left_behind_by_a_herdr_that_was_killed_is_not_a_session_that_runs() {
    let w = world();
    let s = socket_of(&w, "killed");
    let up = runs(&s);
    assert!(sw::herdr::sessions::answers(&s));
    drop(up);
    assert!(sw::herdr::cli::socket_exists(&s) && !sw::herdr::sessions::answers(&s));
}
