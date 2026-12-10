//! What a reminder may say and when: never of a task that waits for you, never before its time, never used up by another
//! event's start, and what is said of a task that has gone on is said so.
use super::*;

/// Case a: two that could not go in are due; one is blocked with a reason between the silent look and the board's next.
#[test]
fn a_due_reminder_does_not_send_the_old_news_of_a_task_blocked_meanwhile() {
    let (w, co) = unpiloted();
    let (a, b) = (its(&w, &co, "Now waiting"), its(&w, &co, "Still ready"));
    keep(&w); rest(&w, &co);
    down(&w, &co);
    ready(&a); ready(&b);
    keep(&w); keep(&w);
    up();
    minutes(15);
    look(&w.socket); silent(&w.socket);
    assert!(blocked(&a, "acces"));
    for _ in 0..3 { keep(&w); }
    assert!(count(&b, "is ready to approve") == 1, "{:?}", accepted());
    let of_a: Vec<Named> = all_named().into_iter().filter(|n| n.tag == tag(&a)).collect();
    assert!(of_a.iter().all(|n| n.event != "is ready to approve" || n.past.as_deref() == Some("needs the human")), "{:?}", accepted());
    rest(&w, &co);
    assert_eq!((count(&a, "is ready to approve"), count(&a, "needs the human")), (1, 1), "{:?}", accepted());
}
/// The same for one that went in and was not taken: its reminder waits in the queue when it is blocked.
#[test]
fn a_reminder_in_the_queue_leaves_out_a_task_blocked_meanwhile() {
    for other in [false, true] {
        let (w, co) = unpiloted();
        let (a, b) = (its(&w, &co, "Now waiting"), its(&w, &co, "Still ready"));
        keep(&w); rest(&w, &co);
        ready(&a); if other { ready(&b); }
        keep(&w); untaken(&w, &co);
        minutes(15);
        silent(&w.socket);
        assert!(blocked(&a, "acces"));
        keep(&w); untaken(&w, &co); keep(&w);
        assert_eq!((again(&a), again(&b)), (0, other as usize), "{:?}", accepted());
        rest(&w, &co);
        assert_eq!((count(&a, "is ready to approve"), count(&a, "needs the human")), (1, 1), "{:?}", accepted());
    }
}
/// Case b: starts for other events, failed ones, use up none of an approval's reminders.
#[test]
fn starts_for_other_events_use_up_no_reminder() {
    for tries in [2, 4] {
        let (w, co) = unpiloted();
        let ids: Vec<String> = (0..=tries).map(|n| its(&w, &co, &format!("T{n}"))).collect();
        keep(&w); rest(&w, &co);
        down(&w, &co);
        ready(&ids[0]); keep(&w); keep(&w);
        for id in &ids[1..] { minutes(1); ready(id); keep(&w); keep(&w); }
        up();
        minutes(15); keep(&w); keep(&w);
        assert_eq!(count(&ids[0], "is ready to approve"), 1, "{tries}: {:?}", accepted());
    }
}
/// Nor do they bring `needs you` forward: 15 minutes, two reminders, 15 minutes.
#[test]
fn needs_you_comes_after_two_reminders_at_their_time_whatever_else_starts_it() {
    let (w, co) = unpiloted();
    let ids: Vec<String> = (0..4).map(|n| its(&w, &co, &format!("T{n}"))).collect();
    keep(&w); rest(&w, &co);
    down(&w, &co);
    ready(&ids[0]); keep(&w);
    for id in &ids[1..] { minutes(1); ready(id); keep(&w); }
    for at in 4..=44 { minutes(1); keep(&w); assert!(!sw::silent::flagged(&task(&ids[0])), "minute {at}"); }
    minutes(1); keep(&w);
    assert!(sw::silent::flagged(&task(&ids[0])), "minute 45");
}
/// The machine's clock set back: what waits is told again 15 minutes from then, not hours later.
#[test]
fn a_clock_set_back_puts_no_reminder_off() {
    let (w, co) = unpiloted();
    let id = its(&w, &co, "Release");
    keep(&w); rest(&w, &co);
    ready(&id); keep(&w); untaken(&w, &co);
    minutes(-300); keep(&w); untaken(&w, &co);
    for _ in 0..2 { minutes(15); keep(&w); untaken(&w, &co); }
    assert_eq!(again(&id), 2, "{:?}", accepted());
    minutes(15); keep(&w);
    assert!(sw::silent::flagged(&task(&id)));
}
/// Said as it stands when it is sent, by the board or a wake.
#[test]
fn an_event_a_task_has_gone_on_from_is_said_in_the_past_with_where_it_stands() {
    for (to, now) in [("working", "at work"), ("asks", "needs the human"), ("done", "is merged")] {
        for on in [false, true] {
            let (w, co) = if on { piloted() } else { unpiloted() };
            let id = own(&w, &co, "Release");
            keep(&w); rest(&w, &co);
            busy(&w, &co);
            ready(&id); keep(&w);
            match to { "asks" => assert!(blocked(&id, "acces")), "done" => merged(&id), _ => set(&id, json!({ "stage": to })) }
            keep(&w);
            rest(&w, &co);
            let said: Vec<Named> = all_named().into_iter().filter(|n| n.tag == tag(&id) && n.event == "is ready to approve").collect();
            assert!(said.len() == 1 && said[0].past.as_deref() == Some(now), "{to} {on}: {:?}", accepted());
            if to != "working" { assert_eq!(count(&id, now), 1, "{to} {on}: {:?}", accepted()); }
        }
    }
}
/// A task that went on before its two failed tries were over: nobody was told, so it is, once its program runs.
#[test]
fn given_up_on_after_its_task_went_on_it_is_told_once_the_program_runs() {
    let (w, co) = unpiloted();
    let (id, next) = (its(&w, &co, "Release"), its(&w, &co, "Next"));
    keep(&w); rest(&w, &co);
    down(&w, &co);
    ready(&id); keep(&w);
    set(&id, json!({ "stage": "working" }));
    for _ in 0..4 { minutes(16); keep(&w); }
    assert!(!sw::silent::flagged(&task(&id)));
    up();
    ready(&next); keep(&w); rest(&w, &co);
    assert_eq!((count(&id, "is ready to approve"), count(&next, "is ready to approve")), (1, 1), "{:?}", accepted());
}
/// Two passes to ready are two waits, each reminded.
#[test]
fn a_task_ready_twice_is_two_waits() {
    let (w, co) = unpiloted();
    let id = its(&w, &co, "Release");
    keep(&w); rest(&w, &co);
    ready(&id); keep(&w); untaken(&w, &co);
    minutes(10);
    set(&id, json!({ "stage": "working" })); keep(&w); ready(&id); keep(&w); untaken(&w, &co);
    minutes(5); keep(&w); untaken(&w, &co);
    assert_eq!(again(&id), 1, "{:?}", accepted());
    minutes(10); keep(&w);
    assert_eq!(again(&id), 2, "{:?}", accepted());
}
/// The first pass to ready has had its two failed tries when it is ready again: the new wait is not marked for the old one.
#[test]
fn a_new_wait_is_not_marked_for_an_old_one_that_had_its_two_reminders() {
    let (w, co) = unpiloted();
    let (id, next) = (its(&w, &co, "Release"), its(&w, &co, "Next"));
    keep(&w); rest(&w, &co);
    down(&w, &co);
    ready(&id); keep(&w);
    for _ in 0..2 { minutes(16); keep(&w); }
    set(&id, json!({ "stage": "working" })); keep(&w); ready(&id); keep(&w);
    for at in 1..=44 { minutes(1); keep(&w); assert!(!sw::silent::flagged(&task(&id)), "minute {at}"); }
    minutes(1); keep(&w);
    assert!(sw::silent::flagged(&task(&id)), "minute 45");
    // Neither was received: both go in once its program runs.
    up();
    ready(&next); keep(&w); rest(&w, &co);
    assert_eq!((count(&id, "is ready to approve"), count(&next, "is ready to approve")), (2, 1), "{:?}", accepted());
}
/// Told, not taken, and autopilot goes off: no reminder of it, and the task is not marked for you. Of the board's news
/// (autopilot waking for nothing) and of a wake's event alike.
#[test]
fn autopilot_off_no_reminder_of_an_event_told_before() {
    for wake in [false, true] {
        let (w, co) = if wake { piloted() } else { unpiloted() };
        let id = if wake { own(&w, &co, "Release") } else { its(&w, &co, "Release") };
        keep(&w); rest(&w, &co);
        ready(&id);
        minutes(2); keep(&w); untaken(&w, &co); keep(&w);
        assert_eq!(count(&id, "is ready to approve"), 1, "wake {wake}: {:?}", accepted());
        really_off();
        for _ in 0..3 { minutes(16); keep(&w); untaken(&w, &co); keep(&w); }
        assert!(again(&id) == 0 && !sw::silent::flagged(&task(&id)), "wake {wake}: {:?}", accepted());
    }
}
