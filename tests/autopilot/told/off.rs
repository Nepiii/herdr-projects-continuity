//! Autopilot off, the board tells a coordinator nothing of its tasks (coordinator/task_news.rs): the human sees it all on
//! the board. On, it is told as before; and turning it on brings no backlog of what happened while it was off.
use super::{hello, its, keep, ready, said, set};
use crate::common;
use common::pilot::*;
use common::*;
use serde_json::json;
use sw::json::*;

#[test]
fn off_a_task_that_needs_you_then_is_ready_tells_its_coordinator_nothing_and_on_it_tells_both() {
    for on in [false, true] {
        let w = pilot_world();
        let co = proj(&w);
        // Off, only a task waiting for approval is told (`approval`, tests/autopilot/approval.rs): left out here.
        ok(&["set", "autopilot.when", "done stuck added", "--project-coordinator", "proj"]);
        hello(&w, &co);
        if on { ok(&["autopilot", "on", "--project", "proj", "--goal", "Docs", "--autopilot.every", "none", "--autopilot.when", "none"]); keep(&w); end_turn(&w, &co); keep(&w); }
        let id = its(&w, &co, "Fix the login");
        keep(&w);
        set(&id, json!({ "stage": "asks", "kind": "question" }));
        keep(&w); keep(&w); end_turn(&w, &co); keep(&w);
        ready(&id);
        keep(&w); end_turn(&w, &co); keep(&w); keep(&w);
        let all = said(&w, &co);
        if on {
            assert!(all.len() == 2 && all[0].contains("(Fix the login) needs the human") && all[1].contains("(Fix the login) is ready to approve"), "{all:?}");
            continue;
        }
        assert!(all.is_empty(), "{all:?}");
        let c = sw::coordinator::state::get(&co).unwrap();
        assert!(c.at("news").arr("pending").is_empty() && !c.arr("queue").iter().any(|m| m.b("news")), "nothing waits: {c:?}");
        // Turned on later: what happened while it was off is no news.
        ok(&["autopilot", "on", "--project", "proj", "--goal", "Docs", "--autopilot.every", "none", "--autopilot.when", "none"]);
        keep(&w); end_turn(&w, &co); keep(&w); keep(&w);
        assert!(said(&w, &co).is_empty(), "{:?}", said(&w, &co));
    }
}
