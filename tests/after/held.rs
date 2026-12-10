//! On the board of 11/11/2026, EXP-19 waited on EXP-16, which Claude's weekly limit stopped, and said "EXP-16 failed"
//! under "needs you". Now it says "waits on EXP-16 (stopped: limit)", with whoever waits on others, nobody told; once
//! EXP-16 is carried on it waits as before, and starts once that one is done. On the terminal board and the web board.
use crate::common;
use crate::after::run;
use crate::limits::usage::{on_11_11, WEEKLY};
use common::*;
use serde_json::json;
use sw::json::*;
use sw::shown::states::{as_row, group_of};

#[test]
fn a_task_that_waits_on_one_a_usage_limit_stopped_waits_on_it_and_goes_on_when_it_recovers() {
    let w = world_with(Opts { repo: true, settings: json!({ "limits.continue": "you" }), ..Default::default() });
    sw::clock::set(Some(on_11_11(15, 56)));
    w.script(json!({ "worker": [{ "files": { "f.txt": "half\n" }, "commit": "half the work", "ends": WEEKLY }] }));
    let dep = w.add("EXP-16");
    delegate(&dep);
    settle(&dep);
    assert!(sw::limits::usage::of(&task(&dep)).is_some(), "{}", task(&dep).at("failure"));
    let id = w.add("EXP-19");
    run(&["delegate", &id, "--after", &dep]).unwrap();
    sw::housekeeping::housekeeping(&w.socket, sw::housekeeping::Force::Yes);
    let t = task(&id);
    assert_eq!((t.s("stage"), t.s("msg"), t.s("afterHeld")), ("after", "waits on PRJ-1 (stopped: limit)", "waits on PRJ-1 (stopped: limit)"));
    assert!(t.at("afterBlocked").is_null());
    assert_eq!(group_of(&as_row(&row(&id))), "waiting on others");
    assert_eq!(sw::notify::event_of(&t), "");
    // Its row says whom it waits on; the one it waits on says it holds it up, in its own group.
    let mut b = common::board::open(&w.root, 40);
    b.s.side = false;
    let text = b.text();
    assert!(text.contains("waits on PRJ-1 (stopped: limit)"), "{text}");
    assert!(text.contains("Holds up PRJ-2"), "{text}");
    assert!(text.contains("Needs you 0"), "{text}");
    let s = common::board::web(&w, "board", json!({}));
    let rows: Vec<String> = s.at("list").arr("groups").iter().filter(|g| g.s("name") == "waiting on others").flat_map(|g| g.arr("rows").iter().map(|r| serde_json::to_string(r).unwrap()).collect::<Vec<_>>()).collect();
    assert!(rows.iter().any(|r| r.contains("waits on PRJ-1 (stopped: limit)")), "{rows:?}");
    // Carried on, it is waited for as before; done, the task that waited starts.
    w.script(json!({ "worker": [{ "status": "working" }] }));
    sw::actions::finish_line::retry(&dep).unwrap();
    sw::housekeeping::housekeeping(&w.socket, sw::housekeeping::Force::Yes);
    let t = task(&id);
    assert_eq!((t.s("msg"), t.at("afterHeld").clone()), ("queued after PRJ-1".into(), serde_json::Value::Null));
    assert_eq!(row(&id).s("state"), "working");
    sw::store::tasks::set(&dep, json!({ "stage": "done" })).unwrap();
    sw::housekeeping::housekeeping(&w.socket, sw::housekeeping::Force::Yes);
    assert_ne!(task(&id).s("stage"), "after", "it went on: {}", task(&id).s("msg"));
}
