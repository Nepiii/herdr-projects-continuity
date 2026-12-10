//! Events of a task that wait to be told, for an autopilot wake or in the coordinator's queue: each is told as it was when
//! it happened, however often it happens (coordinator/task_news.rs).
use super::told::{hello, its, keep, merged, ready, said, set};
use crate::common;
use common::pilot::*;
use common::*;
use serde_json::json;
use sw::json::*;

/// What was said, each event in the words of when it happened: one its task had gone on from is said in the past, with
/// where the task stands now (told_all/reminders.rs looks at that).
fn as_then(words: &str) -> String {
    words.lines().map(|l| l.split("; ").map(|p| p.trim_end_matches('.').split(", now ").next().unwrap().replace("was ready", "is ready").replace("needed the", "needs the").replace("waited for", "waits for").replace("was merged", "is merged")).collect::<Vec<_>>().join("; ")).collect::<Vec<_>>().join("\n")
}

/// Two events of one task wait for a wake, and the day's wakes are used: each is told as it was. Autopilot goes off
/// instead: neither is told.
#[test]
fn events_of_one_task_waiting_for_a_wake_are_each_told_when_no_wake_goes_out() {
    for (first, second, words) in [("approval", "done", ["is ready to approve", "is merged"]), ("asks", "failed", ["needs the human", "failed"])] {
        for how in ["off", "quota"] {
            let w = pilot_world();
            let co = proj(&w);
            hello(&w, &co);
            ok(&["autopilot", "on", "--project", "proj", "--goal", "Docs", "--autopilot.every", "none", "--autopilot.gap", "1m", "--autopilot.when", "done stuck", "--autopilot.approve", "yes"]);
            keep(&w);
            let id = sw::autopilot::add::add(&co, &w.root, "Release", Default::default(), &[], false).unwrap().task.t("id"); // its own to look after
            end_turn(&w, &co); keep(&w); minutes(2); keep(&w);
            busy(&w, &co);
            set(&id, json!({ "stage": first, "kind": "question" })); keep(&w);
            if second == "done" { merged(&id); } else { set(&id, json!({ "stage": second })); }
            keep(&w);
            assert!(said(&w, &co).is_empty(), "{first} {how}: held for the wake");
            assert_eq!(record(&co).arr("pending").len(), 2, "{first} {how}: {:?}", record(&co));
            if how == "off" { ok(&["autopilot", "off", "--project", "proj"]); } else { ok(&["set", "autopilot.wakesPerDay", "1", "--project-coordinator", "proj"]); keep(&w); }
            end_turn(&w, &co); keep(&w); end_turn(&w, &co); keep(&w); keep(&w);
            let all = as_then(&said(&w, &co).join("\n"));
            for x in words { assert_eq!(all.matches(x).count(), if how == "off" { 0 } else { 1 }, "{first} {how}: {:?}", prompts_of(&w, &co)); }
        }
    }
}
#[test]
fn a_task_ready_twice_is_told_twice_whether_a_wake_was_to_say_it_or_the_message_still_waited() {
    // Waiting for a wake that does not go out.
    for how in ["off", "quota"] {
        let w = pilot_world();
        let co = proj(&w);
        hello(&w, &co);
        ok(&["autopilot", "on", "--project", "proj", "--goal", "Docs", "--autopilot.every", "none", "--autopilot.gap", "1m", "--autopilot.when", "done stuck", "--autopilot.approve", "yes"]);
        keep(&w);
        let id = sw::autopilot::add::add(&co, &w.root, "Release", Default::default(), &[], false).unwrap().task.t("id");
        end_turn(&w, &co); keep(&w); minutes(2); keep(&w);
        busy(&w, &co);
        ready(&id); keep(&w); keep(&w); set(&id, json!({ "stage": "working" })); keep(&w); ready(&id); keep(&w); merged(&id); keep(&w);
        if how == "off" { ok(&["autopilot", "off", "--project", "proj"]); } else { ok(&["set", "autopilot.wakesPerDay", "1", "--project-coordinator", "proj"]); keep(&w); }
        end_turn(&w, &co); keep(&w); end_turn(&w, &co); keep(&w); keep(&w);
        let all = as_then(&said(&w, &co).join("\n"));
        assert_eq!((all.matches("is ready to approve").count(), all.matches("is merged").count()), if how == "off" { (0, 0) } else { (2, 1) }, "{how}: {all}");
    }
    // Waiting in the queue, typed in by nobody yet.
    let w = pilot_world();
    let co = proj(&w); news_on(&co);
    hello(&w, &co);
    let id = its(&w, &co, "Release");
    keep(&w);
    let look = || sw::coordinator::task_news::news_tick(&w.socket, &sw::autopilot::limits::board_tasks());
    ready(&id); look(); set(&id, json!({ "stage": "working" })); look(); ready(&id); look(); look();
    keep(&w); keep(&w);
    assert_eq!(as_then(&said(&w, &co).join("\n")).matches("is ready to approve").count(), 2, "{:?}", said(&w, &co));
}

/// The board has news to give and asks herdr: autopilot stops waking for events meanwhile (off, then on for none), and
/// what it hands over is not lost.
#[test]
fn quiet_while_herdr_is_asked_loses_no_event_that_waited_for_a_wake() {
    let w = pilot_world();
    let co = proj(&w);
    hello(&w, &co);
    ok(&any_order::ON);
    keep(&w);
    let id = sw::autopilot::add::add(&co, &w.root, "Release", Default::default(), &[], false).unwrap().task.t("id");
    let other = its(&w, &co, "Other");
    end_turn(&w, &co); keep(&w); minutes(2); keep(&w);
    busy(&w, &co);
    ready(&id); keep(&w); set(&id, json!({ "stage": "working" })); keep(&w); ready(&id); keep(&w);
    // Not its wake's to say: the board asks herdr.
    set(&other, json!({ "stage": "failed" }));
    let inner = sw::herdr::cli::fake().unwrap();
    sw::herdr::cli::set_fake(Some(std::rc::Rc::new(any_order::Meanwhile(inner.clone()))));
    any_order::meanwhile(false, 0);
    sw::coordinator::task_news::news_tick(&w.socket, &sw::autopilot::limits::board_tasks());
    assert!(!any_order::still_armed() && !any_order::waking(&co));
    sw::herdr::cli::set_fake(Some(inner));
    end_turn(&w, &co); keep(&w); end_turn(&w, &co); keep(&w); keep(&w);
    let all = as_then(&said(&w, &co).join("\n"));
    assert_eq!((all.matches("(Release) is ready to approve").count(), all.matches("(Other) failed").count()), (2, 1), "{all}");
}
/// Off between autopilot's look and the board's own in one tick: handed over, and let go.
#[test]
fn off_between_autopilots_look_and_the_boards_tells_nothing() {
    let w = pilot_world();
    let co = proj(&w);
    hello(&w, &co);
    ok(&any_order::ON);
    keep(&w);
    let id = sw::autopilot::add::add(&co, &w.root, "Release", Default::default(), &[], false).unwrap().task.t("id");
    end_turn(&w, &co); keep(&w); minutes(2); keep(&w);
    busy(&w, &co);
    ready(&id);
    sw::autopilot::tick::autopilot_tick(&w.socket, sw::clock::now());
    ok(&["autopilot", "off", "--project", "proj"]);
    end_turn(&w, &co); keep(&w); end_turn(&w, &co); keep(&w); keep(&w);
    assert_eq!(as_then(&said(&w, &co).join("\n")).matches("is ready to approve").count(), 0, "{:?}", said(&w, &co));
    // Ready again after that, autopilot off: not told either.
    set(&id, json!({ "stage": "working" })); keep(&w); ready(&id); keep(&w); keep(&w);
    assert_eq!(as_then(&said(&w, &co).join("\n")).matches("is ready to approve").count(), 0, "{:?}", said(&w, &co));
}
/// The same, and the task has gone on before autopilot went off: the board looks at the tick's own snapshot, and tells
/// nothing.
#[test]
fn off_after_the_task_went_on_in_the_same_tick_tells_nothing() {
    let w = pilot_world();
    let co = proj(&w);
    hello(&w, &co);
    ok(&any_order::ON);
    keep(&w);
    let id = sw::autopilot::add::add(&co, &w.root, "Release", Default::default(), &[], false).unwrap().task.t("id");
    end_turn(&w, &co); keep(&w); minutes(2); keep(&w);
    busy(&w, &co);
    ready(&id);
    let snap = sw::autopilot::limits::board_tasks();
    sw::autopilot::tick::autopilot_tick(&w.socket, sw::clock::now());
    merged(&id);
    ok(&["autopilot", "off", "--project", "proj"]);
    sw::coordinator::task_news::news_tick(&w.socket, &snap);
    end_turn(&w, &co); keep(&w); end_turn(&w, &co); keep(&w); keep(&w);
    let all = as_then(&said(&w, &co).join("\n"));
    assert_eq!((all.matches("is ready to approve").count(), all.matches("is merged").count()), (0, 0), "{all}");
}

/// Random runs: every event announced exactly once.
mod any_order;
