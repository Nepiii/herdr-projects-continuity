//! What waits for you on another machine, from this board: counted, filtered and ordered with this machine's own, and
//! told by this machine's `board.notify` once per event, however many boards on however many machines hear it. This
//! world plays the task's machine (its door, its keeper); the boards that hear it are named `mac` and `vm2`.
use crate::common;
use crate::far as stand_in;
use common::*;
use serde_json::{json, Value};
use sw::json::*;
use sw::notify::far::{heard_as, GRACE, WATCH};
use sw::store::settings::{change::set_value, lookup::Scope};
use sw::store::tasks::{update, Change};

thread_local! { static RAN: std::cell::RefCell<Vec<Vec<String>>> = const { std::cell::RefCell::new(vec![]) }; }
/// The commands run so far for an event (a detached command is a job of its own in a test), each by its environment.
fn ran() -> Vec<Vec<String>> {
    sw::runner::drain_jobs(&|job, _, extra| { if job == "notify" { RAN.with(|r| r.borrow_mut().push(extra.to_vec())); } else { sw::jobs::run_job(job, "", extra); } });
    RAN.with(|r| r.borrow().clone())
}
fn put(id: &str, f: impl FnOnce(&mut Obj)) { update(id, |t| { f(t); Ok(Change::Write) }).unwrap(); sw::clock::advance(10); }
fn keeper() { sw::notify::notify_pass(&sw::store::tasks::list(Default::default())); }
/// A board of `me` asks this machine for its tasks, as its poll does, and claims what is open there through the door.
fn board_hears(me: &str, can_ring: bool) -> (usize, Value) {
    let mut answer = sw::remote::door("list", &json!({ "from": me })).unwrap();
    let n = heard_as(me, "vm", &mut answer, can_ring, |req| sw::remote::door("told", req).map_err(|e| json!(e.msg)));
    (n, answer)
}

#[test]
fn a_task_of_another_machine_that_waits_for_you_is_told_here_once_even_with_two_boards_on_two_machines() {
    let _w = world_with(Opts { repo: true, settings: json!({ "board.notify": "tell-me" }), ..Default::default() });
    sw::clock::set(Some(sw::clock::now()));
    let id = _w.add("Far question");
    // no board of another machine listens: the task's machine tells it itself, at once, as it always did
    put(&id, |t| { t.put("stage", "asks"); t.put("kind", "question"); });
    keeper();
    assert_eq!(ran().len(), 1);
    assert_eq!(board_hears("mac", true).0, 0, "told there already: nothing for mac");
    assert_eq!(ran().len(), 1);
    // mac's board listens now: the next event waits for it, and the keeper there leaves it
    put(&id, |t| { t.put("stage", "failed"); t.put("msg", "Check failed"); });
    keeper(); keeper();
    assert_eq!((ran().len(), task(&id).at("notice").b("open")), (1, true), "{}", task(&id).at("notice"));
    // mac's board claims it and tells it with mac's command, by the id that reaches the task from there
    let (n, answer) = board_hears("mac", true);
    assert_eq!((n, answer.i("toldHere")), (1, 1));
    assert_eq!(ran().last().unwrap(), &vec![format!("HERDR_PROJECTS_ID=vm:{id}"), "HERDR_PROJECTS_TITLE=Far question".into(), "HERDR_PROJECTS_EVENT=failed".into()]);
    // a second board on another machine, a second board on mac, mac's board again, the keeper after the grace: none tells it again
    assert_eq!(board_hears("vm2", true).0 + board_hears("mac", false).0 + board_hears("mac", true).0, 0);
    sw::clock::advance(GRACE + 1);
    board_hears("mac", true);
    keeper();
    assert_eq!(ran().len(), 2);
    assert_eq!(task(&id).at("notice").s("told"), "mac");
    // what a board heard before the claim, claimed late by vm2, wins nothing
    put(&id, |t| { t.put("stage", "approval"); });
    keeper();
    let stale = sw::remote::door("list", &json!({ "from": "vm2" })).unwrap();
    board_hears("mac", true);
    let mut late = stale.clone();
    assert_eq!(heard_as("vm2", "vm", &mut late, true, |req| sw::remote::door("told", req).map_err(|e| json!(e.msg))), 0);
    assert_eq!(ran().len(), 3);
    // no board claims it in time: the task's machine tells it itself after the grace, once
    put(&id, |t| { t.put("stage", "asks"); t.put("kind", "question"); });
    keeper();
    assert_eq!(ran().len(), 3);
    sw::clock::advance(GRACE / 2);
    sw::remote::door("list", &json!({ "from": "mac" })).unwrap(); // mac still listens, but claims nothing
    keeper();
    assert_eq!(ran().len(), 3);
    sw::clock::advance(GRACE);
    keeper(); keeper();
    assert_eq!(ran().len(), 4);
    assert_eq!(board_hears("mac", true).0, 0);
    // a machine on an older program does not know the request: nothing is told here, it tells its own
    put(&id, |t| { t.put("stage", "failed"); });
    keeper();
    let mut old = sw::remote::door("list", &json!({ "from": "mac" })).unwrap();
    assert_eq!(heard_as("mac", "vm", &mut old, true, |_| Ok(json!({ "ok": false, "msg": "Unknown request told" }))), 0);
    assert_eq!(heard_as("mac", "vm", &mut old, true, |_| Err(json!({ "kind": "slow" }))), 0);
    assert_eq!(ran().len(), 4);
    // nobody listens any more: the task's machine tells at once again
    sw::clock::advance(WATCH + GRACE);
    keeper();
    put(&id, |t| { t.put("stage", "approval"); });
    keeper();
    assert_eq!(ran().len(), 6, "the overdue one, then the new one at once");
    assert!(!task(&id).at("notice").b("open"));
}

#[test]
fn with_the_bell_the_board_that_won_rings_once_and_the_task_machines_own_board_does_not() {
    let w = world_with(Opts { repo: true, settings: json!({ "board.notify": "bell" }), ..Default::default() });
    sw::clock::set(Some(sw::clock::now()));
    let id = w.add("Far approval");
    let mut b = common::board::open(&w.root, 40);
    let rings = |fx: &[sw::board::update::Effect]| fx.iter().filter(|e| matches!(e, sw::board::update::Effect::Bell)).count();
    let loaded = |b: &mut common::board::Board| { let d = sw::board::data::load(&sw::board::data::Wants { ids: vec![b.s.sel.clone()], cwd: b.s.ctx.cwd.clone(), ..Default::default() }); rings(&sw::board::update::update(&mut b.s, sw::board::update::Event::Loaded(Box::new(d)))) };
    loaded(&mut b);
    sw::remote::door("list", &json!({ "from": "mac" })).unwrap();
    put(&id, |t| { t.put("stage", "asks"); t.put("kind", "question"); });
    keeper();
    // left open for mac: this machine's own board does not ring
    assert_eq!(loaded(&mut b) + loaded(&mut b), 0);
    // mac's board heard it and won it: it rings once (a web board, which has no bell, claims nothing)
    let (n, mut answer) = board_hears("mac", false);
    assert_eq!(n, 0);
    assert_eq!(heard_as("mac", "vm", &mut answer, true, |req| sw::remote::door("told", req).map_err(|e| json!(e.msg))), 1);
    b.s.remotes.insert("vm".into(), sw::board::data::Remote { machine: sw::remote::Machine { label: "vm".into(), target: "me@vm".into(), ..Default::default() }, ..Default::default() });
    let fx = sw::board::update::update(&mut b.s, sw::board::update::Event::Remote { label: "vm".into(), answer: Ok(answer.clone()) });
    assert_eq!(rings(&fx), 1);
    answer.as_object_mut().unwrap().remove("toldHere");
    assert_eq!(rings(&sw::board::update::update(&mut b.s, sw::board::update::Event::Remote { label: "vm".into(), answer: Ok(answer) })), 0);
    // told by mac: the task's machine's own board still does not ring
    assert_eq!(loaded(&mut b), 0);
    // left open, claimed by no board in time: the task's machine tells it itself, and its own board rings once
    put(&id, |t| { t.put("stage", "failed"); });
    keeper();
    assert_eq!(loaded(&mut b), 0);
    sw::clock::advance(GRACE);
    keeper();
    assert_eq!(loaded(&mut b) + loaded(&mut b), 1);
    let _ = set_value("board.notify", &json!("none"), &Scope::you());
}

#[test]
fn another_machines_tasks_that_need_you_are_counted_filtered_and_ordered_with_this_machines() {
    use sw::board::update::shows::NEEDS;
    let w = world_with(Opts { repo: true, ..Default::default() });
    let mine = w.add("Mine waits");
    put(&mine, |t| { t.put("stage", "asks"); t.put("kind", "question"); t.put("msg", "Which one?"); });
    w.add("Mine to do");
    let mut b = common::board::open(&w.root, 60);
    // vm's list, as its door sends it: one task waits for you, one works, one is to do
    let mut theirs: Vec<Value> = (1..=3).map(stand_in::theirs).collect();
    for (t, (stage, state, msg)) in theirs.iter_mut().zip([("working", "working", "Busy"), ("asks", "blocked", "May I push?"), ("todo", "idle", "")]) {
        t["stage"] = json!(stage); t["state"] = json!(state); t["msg"] = json!(msg);
        if stage == "asks" { t["kind"] = json!("question"); }
    }
    b.s.remotes.insert("vm".into(), sw::board::data::Remote { machine: sw::remote::Machine { label: "vm".into(), target: "me@vm".into(), ..Default::default() }, ..Default::default() });
    sw::board::update::update(&mut b.s, sw::board::update::Event::Remote { label: "vm".into(), answer: Ok(json!({ "host": "vm", "version": sw::store::files::VERSION, "tasks": theirs })) });
    b.s.scope = "*".into();
    sw::board::update::list::relist(&mut b.s);
    assert_eq!(b.s.show_n[NEEDS], 2, "this machine's and vm's: {:?}", b.s.show_n);
    // under Needs you: both, and nothing else
    sw::board::update::shows::set(&mut b.s, NEEDS, &mut vec![]);
    let ids: Vec<String> = b.s.items.iter().map(|r| r.t("id")).collect();
    assert_eq!(ids, vec![mine.clone(), "vm:far/2".to_string()]);
    // under All, as drawn: in vm's part, the one that waits for you comes first, before the one at work and the one to
    // do, as in this machine's; the filter row counts both
    sw::board::update::shows::set(&mut b.s, 0, &mut vec![]);
    let text = b.text();
    let at = |what: &str| text.find(what).unwrap_or_else(|| panic!("{what}: {text}"));
    assert!(at("PRJ-1 Mine waits") < at("PRJ-2 Mine to do") && at("PRJ-2 Mine to do") < at("#2    Theirs 2") && at("#2    Theirs 2") < at("#1    Theirs 1") && at("#1    Theirs 1") < at("#3    Theirs 3"), "{text}");
    assert!(regex::Regex::new(r"Needs( you)? 2 ").unwrap().is_match(&text), "{text}");
}

#[test]
fn the_boards_poll_says_it_listens_only_when_it_would_tell_and_claims_and_tells_what_is_open_there() {
    let w = world_with(Opts { repo: true, settings: json!({ "board.notify": "none", "board.machines": "vm-b" }), ..Default::default() });
    let f = stand_in::Far::new(&w.base);
    let mut open = stand_in::theirs(1);
    open["stage"] = json!("asks"); open["kind"] = json!("question");
    open["notice"] = json!({ "event": "needs you", "stage": "asks", "at": 5, "open": true });
    f.tasks("vm-b", "1.0.0", json!([open]));
    f.answers("vm-b", "told", &json!({ "ok": true, "told": [{ "id": "far/1", "title": "Theirs 1", "event": "needs you" }] }));
    let m = sw::remote::machines().into_iter().next().unwrap();
    let asked = |what: &str| f.asked().into_iter().filter(|(_, w, _)| w == what).map(|(_, _, a)| a).collect::<Vec<Value>>();
    // `none` here: it does not say it listens, so vm-b tells its own at once, and it claims nothing
    let answer = sw::remote::ask_list(&m, 20000).unwrap();
    assert_eq!((asked("list").last().unwrap(), asked("told").len(), answer.i("toldHere")), (&Value::Null, 0, 0));
    // the web board under `bell` has no bell: the same
    set_value("board.notify", &json!("bell"), &Scope::you()).unwrap();
    sw::remote::ask_list_for(&m, 20000, false).unwrap();
    assert_eq!((asked("list").last().unwrap(), asked("told").len()), (&Value::Null, 0));
    // a command here: it says it listens, claims the open event there, and tells it with this machine's command
    set_value("board.notify", &json!("tell-me"), &Scope::you()).unwrap();
    let answer = sw::remote::ask_list_for(&m, 20000, false).unwrap();
    assert_eq!(asked("list").last().unwrap().s("from"), sw::util::hostname());
    let told = asked("told");
    assert_eq!((told.len(), told[1].at("acked").as_array().map(|a| a.len())), (2, Some(1)), "claimed, then said told: {told:?}");
    let claim = told[0].clone();
    assert_eq!((claim.s("from"), claim.at("events")), (sw::util::hostname().as_str(), &json!([{ "id": "far/1", "event": "needs you", "stage": "asks", "at": 5 }])));
    assert_eq!(answer.i("toldHere"), 1);
    assert_eq!(ran().last().unwrap(), &vec!["HERDR_PROJECTS_ID=vm-b:far/1".to_string(), "HERDR_PROJECTS_TITLE=Theirs 1".into(), "HERDR_PROJECTS_EVENT=needs you".into()]);
    let _ = set_value("board.notify", &json!("none"), &Scope::you());
}

/// A board of `me` whose link to this machine loses some answers: `lose(req)` says which.
fn hears_lossy(me: &str, lose: impl Fn(&Value) -> bool) -> usize {
    let mut answer = sw::remote::door("list", &json!({ "from": me })).unwrap();
    heard_as(me, "vm", &mut answer, true, |req| { let a = sw::remote::door("told", req).map_err(|e| json!(e.msg)); if lose(req) { Err(json!({ "kind": "slow" })) } else { a } })
}

#[test]
fn a_claim_whose_answer_or_acknowledgement_was_lost_is_still_told_once() {
    let w = world_with(Opts { repo: true, settings: json!({ "board.notify": "tell-me" }), ..Default::default() });
    sw::clock::set(Some(sw::clock::now()));
    let id = w.add("Far question");
    sw::remote::door("list", &json!({ "from": "mac" })).unwrap();
    // the claim went through there, its answer was lost on the way back: nothing told yet
    put(&id, |t| { t.put("stage", "asks"); t.put("kind", "question"); });
    keeper();
    assert_eq!(hears_lossy("mac", |r| r.at("events").is_array()), 0);
    assert_eq!((ran().len(), task(&id).at("notice").b("pending")), (0, true));
    // vm2 cannot take it, mac's next poll claims it again and tells it, once
    assert_eq!(hears_lossy("vm2", |_| false), 0);
    assert_eq!(hears_lossy("mac", |_| false), 1);
    assert_eq!(hears_lossy("mac", |_| false), 0);
    assert_eq!(ran().len(), 1);
    assert!(!task(&id).at("notice").b("pending"));
    sw::clock::advance(GRACE + 1);
    keeper();
    assert_eq!(ran().len(), 1, "said told: the keeper leaves it");
    // told, but the word that it was told was lost: claimed again, not told again
    put(&id, |t| { t.put("stage", "failed"); });
    sw::remote::door("list", &json!({ "from": "mac" })).unwrap();
    keeper();
    assert_eq!(hears_lossy("mac", |r| r.at("acked").is_array()), 1);
    assert_eq!(hears_lossy("mac", |_| false), 0);
    assert_eq!(ran().len(), 2);
    assert!(!task(&id).at("notice").b("pending"));
    // the claim's answer lost and mac gone: the task's machine tells it itself once the grace is past
    put(&id, |t| { t.put("stage", "approval"); });
    keeper();
    hears_lossy("mac", |r| r.at("events").is_array());
    keeper();
    assert_eq!(ran().len(), 2);
    sw::clock::advance(GRACE + 1);
    keeper(); keeper();
    assert_eq!(ran().len(), 3);
    assert_eq!(task(&id).at("notice").s("told"), sw::util::hostname());
}

#[test]
fn a_board_open_here_keeps_this_machines_own_events_here_even_while_another_machine_listens() {
    let w = world_with(Opts { repo: true, settings: json!({ "board.notify": "tell-me" }), ..Default::default() });
    sw::clock::set(Some(sw::clock::now()));
    let id = w.add("Mine");
    sw::remote::door("list", &json!({ "from": "mac" })).unwrap();
    sw::notify::far::board_here(); // this machine's board asked another machine, as it would tell
    put(&id, |t| { t.put("stage", "failed"); t.put("msg", "Check failed"); });
    keeper();
    assert_eq!(ran().len(), 1);
    assert!(!task(&id).at("notice").b("open"));
    assert_eq!(board_hears("mac", true).0, 0);
    // that board closed: after a minute, mac's board gets the next one
    sw::clock::advance(WATCH);
    sw::remote::door("list", &json!({ "from": "mac" })).unwrap();
    put(&id, |t| { t.put("stage", "approval"); });
    keeper();
    assert_eq!((ran().len(), board_hears("mac", true).0), (1, 1));
}

#[test]
fn two_events_won_in_one_poll_ring_twice() {
    let w = world_with(Opts { repo: true, settings: json!({ "board.notify": "bell" }), ..Default::default() });
    let mut b = common::board::open(&w.root, 40);
    b.s.remotes.insert("vm".into(), sw::board::data::Remote { machine: sw::remote::Machine { label: "vm".into(), target: "me@vm".into(), ..Default::default() }, ..Default::default() });
    let fx = sw::board::update::update(&mut b.s, sw::board::update::Event::Remote { label: "vm".into(), answer: Ok(json!({ "host": "vm", "tasks": [], "toldHere": 2 })) });
    assert_eq!(fx.iter().filter(|e| matches!(e, sw::board::update::Effect::Bell)).count(), 2);
}
