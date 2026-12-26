//! What a task still waits for is worked out when it is shown: an archived or stopped one, which no pass brings up to
//! date, never says it is queued or waits for a task that is done. Showing it changes and starts nothing.
use crate::common;
use common::board::open;
use common::*;
use serde_json::{json, Value};
use sw::cli::{flags::parse, tasks::command};
use sw::json::*;
use sw::shown::states::as_row;

fn run(a: &[&str]) -> (Value, String) { command(a[0], &parse(&a.iter().map(|s| s.to_string()).collect::<Vec<_>>())).unwrap_or_else(|e| panic!("{}", e.msg)) }
fn housekeep(w: &World) { sw::housekeeping::housekeeping(&w.socket, sw::housekeeping::Force::Yes); }
fn after(id: &str) -> Value { sw::actions::finish_line::details(id).unwrap().at("after").clone() }
fn panel(w: &World, id: &str) -> String {
    let mut b = open(&w.root, 30);
    b.load();
    sw::board::view::panel::panel(&mut b.s, &b.theme, &as_row(&row(id)), 100, false, 0).iter().map(|l| l.text()).collect::<Vec<_>>().join("\n")
}

#[test]
fn an_archived_task_is_never_said_to_wait_or_to_be_queued() {
    let w = world();
    let (dep, id) = (w.add("First"), w.add("Second"));
    run(&["delegate", &id, "--after", &dep]);
    sw::actions::archive::archive(&id).unwrap();
    let was = task(&id);
    let never = |left: Value| {
        let d = after(&id);
        assert_eq!((d.at("waiting"), d.at("left"), d.at("waitsForYou"), d.at("waitsOn")), (&json!(false), &left, &Value::Null, &Value::Null));
        let d = sw::actions::finish_line::details(&id).unwrap();
        assert_eq!((d.at("task").s("msg"), d.at("queue")), ("", &Value::Null));
        let r = row(&id);
        assert_eq!((r.s("state"), r.s("note")), ("idle", ""));
        let (v, text) = run(&["list", "--here", "--all"]);
        assert!(!text.contains("queued") && !v.to_string().contains("queued"), "{text}\n{v}");
        let p = panel(&w, &id);
        assert!(!p.contains("queued") && !p.contains("Starts after"), "{p}");
        assert!(run(&["after", &id]).1.contains("is to wait for"));
        let sent = sw::remote::door("list", &json!({})).unwrap();
        assert!(!sent.arr("tasks").iter().find(|t| t.s("id") == id).unwrap().to_string().contains("queued after"));
    };
    never(json!([dep]));
    sw::store::tasks::set(&dep, json!({ "stage": "done" })).unwrap();
    never(json!([]));
    assert!(panel(&w, &id).contains("To wait for  PRJ-1 (done)"), "{}", panel(&w, &id));
    let e = sw::actions::start::delegate(&id, vec![]).unwrap_err().msg;
    assert!(e.contains("is archived"), "{e}");
    housekeep(&w);
    assert_eq!(task(&id), was, "nothing written, started or restored");
}

#[test]
fn a_task_whose_wait_was_stopped_no_longer_lists_what_is_done_since() {
    let w = world();
    let (a, b, id) = (w.add("First"), w.add("Other"), w.add("Second"));
    run(&["delegate", &id, "--after", &format!("{a},{b}")]);
    run(&["stop", &id]);
    let was = task(&id);
    sw::store::tasks::set(&a, json!({ "stage": "done" })).unwrap();
    assert_eq!((after(&id).at("waiting"), after(&id).at("left")), (&json!(false), &json!([b])));
    assert!(panel(&w, &id).contains("To wait for  PRJ-1 (done), PRJ-2"), "{}", panel(&w, &id));
    sw::store::tasks::set(&b, json!({ "stage": "done" })).unwrap();
    assert_eq!(after(&id).at("left"), &json!([]));
    housekeep(&w);
    assert_eq!(task(&id), was);
    assert!(starts(&w).is_empty());
}

#[test]
fn an_active_wait_that_is_over_says_so_at_once_and_still_starts_by_itself() {
    let w = world();
    w.script(json!({ "worker": [{ "status": "working" }] }));
    let (a, b, id) = (w.add("First"), w.add("Other"), w.add("Second"));
    run(&["delegate", &id, "--after", &format!("{a},{b}")]);
    sw::store::tasks::set(&a, json!({ "stage": "done" })).unwrap();
    // Before any pass has looked.
    assert_eq!((sw::shown::queue::words(&row(&id)).as_str(), after(&id).at("left")), ("queued after PRJ-2", &json!([b])));
    assert!(panel(&w, &id).contains("PRJ-1 (done), PRJ-2"));
    sw::store::tasks::set(&b, json!({ "stage": "failed" })).unwrap();
    assert_eq!((row(&id).s("note"), after(&id).s("waitsOn")), ("waits on PRJ-2 (failed)", "waits on PRJ-2 (failed)"));
    sw::store::tasks::set(&b, json!({ "stage": "done" })).unwrap();
    assert_eq!((sw::shown::queue::words(&row(&id)).as_str(), after(&id).at("waiting")), ("waiting for a free slot", &json!(false)));
    assert_eq!(task(&id).s("stage"), "after");
    housekeep(&w);
    assert_eq!((settle(&id).s("stage"), starts(&w).len()), ("working", 1));
}
