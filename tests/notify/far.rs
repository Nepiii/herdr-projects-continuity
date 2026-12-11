//! What waits for you on another machine, from this board: counted, filtered and ordered with this machine's own, and
//! told by this machine's `board.notify` as well as by its own machine's, each event once on this machine however
//! many of its boards read it, with nothing written there. vm-b's answers come from a stand-in for ssh.
use crate::common;
use crate::far as stand_in;
use common::*;
use serde_json::{json, Value};
use sw::json::*;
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
/// vm-b's task 1, as its door lists it: waiting for you since `at` (its machine's clock) with `event`, or not.
fn far_task(event: &str, at: i64) -> Value {
    let mut t = stand_in::theirs(1);
    if !event.is_empty() { t["stage"] = json!("asks"); t["kind"] = json!("question"); t["notice"] = json!({ "event": event, "stage": "asks", "at": at }); }
    t
}
fn vm_b() -> sw::remote::Machine { sw::remote::machines().into_iter().next().unwrap() }
fn told_env(event: &str) -> Vec<String> { vec!["HERDR_PROJECTS_ID=vm-b:far/1".into(), "HERDR_PROJECTS_TITLE=Theirs 1".into(), format!("HERDR_PROJECTS_EVENT={event}")] }

#[test]
fn a_task_of_another_machine_that_newly_waits_for_you_is_told_here_once_and_nothing_is_written_there() {
    let w = world_with(Opts { repo: true, settings: json!({ "board.notify": "tell-me", "board.machines": "vm-b" }), ..Default::default() });
    sw::clock::set(Some(sw::clock::now()));
    let start = sw::clock::now();
    let f = stand_in::Far::new(&w.base);
    // what waited there before this machine's boards started to follow it is not told
    f.tasks("vm-b", "1.0.0", json!([far_task("needs you", start - 60_000)]));
    assert_eq!(sw::remote::ask_list(&vm_b(), 20000).unwrap().i("toldHere"), 0);
    assert_eq!(ran().len(), 0);
    // it starts to wait for you again (its machine noted it since): told here, once, by the id that reaches it from here
    f.tasks("vm-b", "1.0.0", json!([far_task("failed", start + 9)]));
    assert_eq!(sw::remote::ask_list(&vm_b(), 20000).unwrap().i("toldHere"), 1);
    // read again, by this board, by the web board, by a second board of this machine: told already
    sw::remote::ask_list(&vm_b(), 20000).unwrap();
    sw::remote::ask_list_for(&vm_b(), 20000, false).unwrap();
    assert_eq!(ran(), vec![told_env("failed")]);
    // the same event noted anew there (another moment): a new event, told
    f.tasks("vm-b", "1.0.0", json!([far_task("failed", start + 12)]));
    sw::remote::ask_list(&vm_b(), 20000).unwrap();
    assert_eq!(ran().len(), 2);
    // only its list was asked of vm-b, with nothing: nothing is claimed or noted there
    assert!(f.asked().iter().all(|(_, what, arg)| what == "list" && arg.is_null()), "{:?}", f.asked());
    // a lost answer changes nothing: nothing told, and the next answer tells what is new since
    f.ends("vm-b", "list", "", "", 255);
    assert!(sw::remote::ask_list(&vm_b(), 20000).is_err());
    f.tasks("vm-b", "1.0.0", json!([far_task("ready to approve", start + 20)]));
    sw::remote::ask_list(&vm_b(), 20000).unwrap();
    assert_eq!(ran().last().unwrap(), &told_env("ready to approve"));
    assert_eq!(ran().len(), 3);
    // `none` here: nothing told; the web board under `bell`, which has no bell, neither
    f.tasks("vm-b", "1.0.0", json!([far_task("needs you", start + 30)]));
    set_value("board.notify", &json!("none"), &Scope::you()).unwrap();
    assert_eq!(sw::remote::ask_list(&vm_b(), 20000).unwrap().i("toldHere"), 0);
    set_value("board.notify", &json!("bell"), &Scope::you()).unwrap();
    f.tasks("vm-b", "1.0.0", json!([far_task("needs you", start + 31)]));
    assert_eq!(sw::remote::ask_list_for(&vm_b(), 20000, false).unwrap().i("toldHere"), 0);
    assert_eq!(ran().len(), 3);
}

#[test]
fn this_machines_own_tasks_are_told_here_as_before_whatever_another_machines_link_loses() {
    let w = world_with(Opts { repo: true, settings: json!({ "board.notify": "tell-me", "board.machines": "vm-b" }), ..Default::default() });
    sw::clock::set(Some(sw::clock::now()));
    let f = stand_in::Far::new(&w.base);
    let id = w.add("Mine");
    let start = sw::clock::now();
    f.tasks("vm-b", "1.0.0", json!([far_task("needs you", start - 5)]));
    sw::remote::ask_list(&vm_b(), 20000).unwrap();
    assert_eq!(ran().len(), 0);
    // vm-b's link breaks while this machine's task starts to wait: its own command runs at once, once
    f.ends("vm-b", "list", "", "ssh: connect to host vm-b port 22: Connection timed out\n", 255);
    put(&id, |t| { t.put("stage", "failed"); t.put("msg", "Check failed"); });
    assert!(sw::remote::ask_list(&vm_b(), 20000).is_err());
    keeper(); keeper();
    assert_eq!(ran(), vec![vec![format!("HERDR_PROJECTS_ID={id}"), "HERDR_PROJECTS_TITLE=Mine".into(), "HERDR_PROJECTS_EVENT=failed".into()]]);
    // back, with a new event there: told here as well, and this machine's own is not told again
    f.tasks("vm-b", "1.0.0", json!([far_task("failed", start + 9)]));
    sw::remote::ask_list(&vm_b(), 20000).unwrap();
    keeper();
    assert_eq!(ran().len(), 2);
    assert_eq!(ran().last().unwrap(), &told_env("failed"));
}

#[test]
fn with_the_bell_each_event_of_another_machine_told_here_rings_once() {
    let w = world_with(Opts { repo: true, settings: json!({ "board.notify": "bell" }), ..Default::default() });
    let mut b = common::board::open(&w.root, 40);
    b.s.remotes.insert("vm".into(), sw::board::data::Remote { machine: sw::remote::Machine { label: "vm".into(), target: "me@vm".into(), ..Default::default() }, ..Default::default() });
    let rings = |b: &mut common::board::Board, told: i64| sw::board::update::update(&mut b.s, sw::board::update::Event::Remote { label: "vm".into(), answer: Ok(json!({ "host": "vm", "tasks": [], "toldHere": told })) }).iter().filter(|e| matches!(e, sw::board::update::Effect::Bell)).count();
    assert_eq!((rings(&mut b, 2), rings(&mut b, 0)), (2, 0));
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

/// (a) The line under which nothing is told is when this machine's boards started to follow the machine (their first
/// try, answered or not), never its first answer: what started to wait during a first outage is told when it answers.
#[test]
fn an_event_noted_during_the_first_outage_of_a_machine_is_told_at_its_first_answer() {
    let w = world_with(Opts { repo: true, settings: json!({ "board.notify": "tell-me", "board.machines": "vm-b" }), ..Default::default() });
    sw::clock::set(Some(sw::clock::now()));
    let f = stand_in::Far::new(&w.base);
    f.ends("vm-b", "list", "", "ssh: connect to host vm-b port 22: Connection timed out\n", 255);
    let start = sw::clock::now();
    assert!(sw::remote::ask_list(&vm_b(), 20000).is_err());
    // its task fails meanwhile (its own machine tells nobody: `none` there); one that waited before is not told
    sw::clock::advance(30_000);
    f.tasks("vm-b", "1.0.0", json!([far_task("failed", start + 20_000), { "id": "far/2", "title": "Older", "stage": "asks", "kind": "question", "notice": { "event": "needs you", "stage": "asks", "at": start - 1 } }]));
    sw::remote::ask_list(&vm_b(), 20000).unwrap();
    sw::remote::ask_list(&vm_b(), 20000).unwrap();
    assert_eq!(ran(), vec![told_env("failed")]);
}

/// (b) What was told is only added to: a list answered late, taken before the event, takes nothing away, so the same
/// event is never told twice.
#[test]
fn a_late_list_taken_before_an_event_does_not_make_it_told_twice() {
    let w = world_with(Opts { repo: true, settings: json!({ "board.notify": "tell-me", "board.machines": "vm-b" }), ..Default::default() });
    sw::clock::set(Some(sw::clock::now()));
    let f = stand_in::Far::new(&w.base);
    let start = sw::clock::now();
    f.tasks("vm-b", "1.0.0", json!([far_task("", 0)]));
    sw::remote::ask_list(&vm_b(), 20000).unwrap();
    // the first board hears the failure; the second board's list, taken before it, comes in late; then the failure again
    f.tasks("vm-b", "1.0.0", json!([far_task("failed", start + 7)]));
    sw::remote::ask_list(&vm_b(), 20000).unwrap();
    f.tasks("vm-b", "1.0.0", json!([far_task("", 0)]));
    sw::remote::ask_list_for(&vm_b(), 20000, false).unwrap();
    f.tasks("vm-b", "1.0.0", json!([far_task("failed", start + 7)]));
    sw::remote::ask_list(&vm_b(), 20000).unwrap();
    assert_eq!(ran(), vec![told_env("failed")]);
    // remembered for a month, then dropped by age alone
    sw::clock::advance(29 * 24 * 3_600_000);
    sw::remote::ask_list(&vm_b(), 20000).unwrap();
    assert_eq!(ran().len(), 1);
}
