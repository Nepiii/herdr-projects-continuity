//! What happens while a message is being given to herdr: autopilot switched, an answer that says nothing, a pump that
//! ends, an event of another task. And two events of one task in one wake, eleven in one message, two between two looks.
use super::*;

// The known cases.

#[test]
fn autopilot_stops_waking_while_a_wake_is_accepted_does_not_repeat_its_event() {
    let (w, co) = piloted();
    let id = own(&w, &co, "Release");
    keep(&w);
    let c2 = co.clone();
    around(|| {}, "", move || { assert!(!record(&c2).at("wake").b("typedAt"), "not written down yet"); stop_waking(); });
    ready(&id);
    minutes(2); keep(&w); rest(&w, &co);
    assert!(!waking(&co));
    assert_eq!(count(&id, "is ready to approve"), 1, "{:?}", accepted());
    // Its turn stays a wake's: nothing it writes passes for your word.
    assert!(record(&co).at("turn").b("typedAt"));
    assert!(record(&co).at("wake").is_null());
}
#[test]
fn a_wake_after_a_task_was_ready_twice_says_it_twice() {
    let (w, co) = piloted();
    let id = own(&w, &co, "Release");
    keep(&w);
    busy(&w, &co);
    ready(&id); keep(&w); set(&id, json!({ "stage": "working" })); keep(&w); ready(&id); keep(&w);
    rest(&w, &co);
    assert_eq!(count(&id, "is ready to approve"), 2, "{:?}", accepted());
}
#[test]
fn eleven_events_at_once_are_all_named() {
    let (w, co) = piloted();
    stop_waking();
    let ids: Vec<String> = (1..=11).map(|n| its(&w, &co, &format!("T{n}"))).collect();
    keep(&w); rest(&w, &co);
    busy(&w, &co);
    for id in &ids { ready(id); }
    keep(&w); rest(&w, &co);
    for id in &ids { assert_eq!(count(id, "is ready to approve"), 1, "{id} {:?}", accepted()); }
}

// The same moment, the other way round: what comes while herdr is given a message.

#[test]
fn an_event_seen_while_a_message_goes_in_is_told_after_it() {
    for wake in [true, false] {
        for within in [true, false] { // before herdr has it, or after it took it
            let (w, co) = piloted();
            let (a, b) = if wake { (own(&w, &co, "One"), own(&w, &co, "Two")) } else { stop_waking(); (its(&w, &co, "One"), its(&w, &co, "Two")) };
            keep(&w); rest(&w, &co);
            let (b2, so) = (b.clone(), w.socket.clone());
            let f = move || { ready(&b2); look(&so); };
            if within { around(|| {}, "", f); } else { around(f, "", || {}); }
            ready(&a);
            minutes(2); keep(&w); rest(&w, &co);
            assert_eq!((count(&a, "is ready to approve"), count(&b, "is ready to approve")), (1, 1), "wake {wake} {within}: {:?}", accepted());
        }
    }
}
#[test]
fn a_wake_herdr_refuses_while_autopilot_goes_off_never_goes_in_and_nobody_says_it() {
    for code in ["agent_blocked", "failed"] {
        let (w, co) = piloted();
        let (id, next) = (own(&w, &co, "Release"), its(&w, &co, "Next"));
        keep(&w); rest(&w, &co);
        around(really_off, code, || {});
        ready(&id);
        minutes(2); keep(&w);
        assert!(!sw::coordinator::state::get(&co).unwrap().arr("queue").iter().any(|m| m.b("autopilot")), "{code}: no wake waits while autopilot is off");
        ready(&next);
        rest(&w, &co);
        // Off, the board tells nothing: you see it on the board.
        assert_eq!((count(&id, "is ready to approve"), count(&next, "is ready to approve")), (0, 0), "{code}: {:?}", accepted());
    }
}
#[test]
fn a_wake_whose_pump_ended_while_it_went_in_is_said_again_also_when_autopilot_stops_waking() {
    let (w, co) = piloted();
    let id = own(&w, &co, "Release");
    keep(&w); rest(&w, &co);
    ready(&id);
    look(&w.socket);
    sw::runner::JOBS.with(|j| j.borrow_mut().clear()); // its pump: one that takes the wake up, and is gone
    sw::coordinator::state::change(&co, |c| {
        let gone = json!({ "pid": 999_999_999, "start": "", "started": 1 });
        let mut q = c.arr("queue").to_vec();
        for m in q.iter_mut() { m["handing"] = gone.clone(); }
        c.put("queue", q); c.put("pump", gone); true
    }).unwrap();
    stop_waking();
    keep(&w); rest(&w, &co);
    assert_eq!(count(&id, "is ready to approve"), 1, "{:?}", accepted());
}
#[test]
fn a_task_ready_whose_merge_then_fails_is_ready_once_when_no_wake_goes_out() {
    let (w, co) = piloted();
    let id = own(&w, &co, "Release");
    keep(&w); rest(&w, &co);
    busy(&w, &co);
    ready(&id); keep(&w); set(&id, json!({ "mergeFailed": true })); keep(&w);
    stop_waking();
    rest(&w, &co);
    assert_eq!(count(&id, "is ready to approve"), 1, "{:?}", accepted());
}

/// herdr answers `timeout` and never had the words (`agent prompt` says so, and the program stays as it was).
#[test]
fn a_message_herdr_never_took_though_it_said_timeout_is_told_again() {
    for how in ["off", "on", "board"] {
        let (w, co) = piloted();
        if how == "board" { stop_waking(); }
        let (id, next) = (if how == "board" { its(&w, &co, "Release") } else { own(&w, &co, "Release") }, its(&w, &co, "Next"));
        keep(&w); rest(&w, &co);
        around(|| {}, "lost", move || if how == "off" { stop_waking() });
        ready(&id);
        minutes(2); keep(&w); rest(&w, &co);
        ready(&next);
        for _ in 0..4 { minutes(16); rest(&w, &co); }
        assert_eq!((count(&id, "is ready to approve"), count(&next, "is ready to approve")), (1, 1), "{how}: {:?}", accepted());
    }
}
/// No event follows: told again by itself, in autopilot or off it.
#[test]
fn a_last_message_herdr_never_took_is_told_without_another_event() {
    for how in ["off", "on", "board", "closed"] {
        let (w, co) = piloted();
        if how == "board" { stop_waking(); }
        let id = if how == "board" { its(&w, &co, "Release") } else { own(&w, &co, "Release") };
        keep(&w); rest(&w, &co);
        around(|| {}, "lost", move || if ["off", "closed"].contains(&how) { stop_waking() });
        ready(&id);
        minutes(2); keep(&w);
        if how == "closed" { sw::coordinator::requests::stop(co.clone()).unwrap(); keep(&w); }
        for _ in 0..4 { minutes(16); rest(&w, &co); }
        assert_eq!(count(&id, "is ready to approve"), 1, "{how}: {:?}", accepted());
    }
}
/// The next event comes while it is in a turn: what was not taken goes in with it after that turn, with no other wait.
#[test]
fn what_was_not_taken_goes_in_with_an_event_that_came_during_a_turn() {
    let (w, co) = piloted();
    stop_waking();
    let (id, next) = (its(&w, &co, "Release"), its(&w, &co, "Next"));
    keep(&w); rest(&w, &co);
    around(|| {}, "lost", || {});
    ready(&id); keep(&w);
    busy(&w, &co);
    ready(&next); keep(&w);
    end_turn(&w, &co); keep(&w); keep(&w);
    assert_eq!((count(&id, "is ready to approve"), count(&next, "is ready to approve")), (1, 1), "{:?}", accepted());
}
/// A turn started by hand while herdr answers timeout stands for nothing: told again, also where it went in after all.
#[test]
fn after_a_timeout_it_is_told_again_whatever_turn_runs() {
    for taken in [false, true] {
        for end in [false, true] {
            let (w, co) = piloted();
            let (id, next) = (own(&w, &co, "Release"), its(&w, &co, "Next"));
            keep(&w); rest(&w, &co);
            let (fake, pane) = (w.fake.clone(), pane_of(&co));
            around(|| {}, if taken { "timeout" } else { "lost" }, move || {
                stop_waking();
                let mut st = fake.st.borrow_mut();
                let seq = st.i("seq") + 1; st["seq"] = json!(seq);
                for p in st["panes"].as_array_mut().unwrap() { if p.s("pane_id") == pane { p["agent"]["status"] = json!(if end { "done" } else { "working" }); p["agent"]["seq"] = json!(seq); if end { p["agent"]["completion"] = json!(seq); } } }
            });
            ready(&id);
            minutes(2); keep(&w); rest(&w, &co);
            ready(&next);
            for _ in 0..4 { minutes(16); rest(&w, &co); }
            assert_eq!((count(&id, "is ready to approve"), count(&next, "is ready to approve")), (1 + taken as usize, 1), "{taken} {end}: {:?}", accepted());
        }
    }
}
/// Two changes of a task between two looks of the keeper, and one that is archived right after.
#[test]
fn what_happens_between_two_looks_of_the_keeper_is_told_whole() {
    use sw::actions::filing::{report, Report};
    for on in [false, true] {
        let (w, co) = piloted();
        if !on { stop_waking(); }
        let (id, gone) = (its(&w, &co, "Release"), its(&w, &co, "Gone"));
        keep(&w); rest(&w, &co);
        report(&id, Report { state: "blocked".into(), motif: Some("regle-metier".into()), msg: "Which?".into(), ..Default::default() }).unwrap();
        report(&id, Report { state: "error".into(), msg: "No".into(), ..Default::default() }).unwrap();
        merged(&gone);
        set(&gone, json!({ "archivedAt": 1 }));
        keep(&w); rest(&w, &co);
        assert_eq!((count(&id, "needs the human"), count(&id, "failed"), count(&gone, "is merged")), (1, 1, 1), "{on} {:?}", accepted());
        // Ready, at work and ready again: twice.
        set(&id, json!({ "stage": "approval", "failure": null })); set(&id, json!({ "stage": "working" })); set(&id, json!({ "stage": "approval" }));
        keep(&w); rest(&w, &co);
        assert_eq!(count(&id, "is ready to approve"), 2, "{on} {:?}", accepted());
        set(&gone, json!({ "archivedAt": null })); keep(&w); rest(&w, &co);
        assert_eq!(count(&gone, "is merged"), 1, "{on} {:?}", accepted());
    }
}
/// Never taken is never told: also of a task that waits for you, and with reminders off.
#[test]
fn what_was_never_taken_is_told_of_a_task_that_waits_for_you_and_with_reminders_off() {
    for how in ["motif", "none"] {
        let (w, co) = unpiloted();
        let id = its(&w, &co, "Release");
        keep(&w); rest(&w, &co);
        if how == "none" { ok(&["set", "board.silentAfter", "none"]); }
        around(|| {}, "lost", || {});
        if how == "motif" { assert!(blocked(&id, "acces")); } else { ready(&id); }
        keep(&w);
        for _ in 0..4 { minutes(16); rest(&w, &co); }
        assert_eq!((count(&id, if how == "motif" { "needs the human" } else { "is ready to approve" }), again(&id)), (1, 0), "{how}: {:?}", accepted());
    }
}
