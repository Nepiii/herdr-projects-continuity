//! Found by the first review: a block at the last moment, words alike, news never received, the clock, and what an
//! earlier version kept.
use super::*;

#[test]
fn news_never_received_is_told_after_its_task_was_marked_for_you() {
    let (w, co) = unpiloted();
    let (id, next) = (its(&w, &co, "Release"), its(&w, &co, "Another release"));
    keep(&w); rest(&w, &co);
    around(|| {}, "lost", || {});
    ready(&id);
    keep(&w); keep(&w);
    assert_eq!(count(&id, "is ready to approve"), 0);
    down(&w, &co);
    for _ in 0..3 { minutes(15); keep(&w); keep(&w); }
    assert!(sw::silent::flagged(&task(&id)), "{:?}", accepted());
    up();
    ready(&next); keep(&w); rest(&w, &co);
    assert_eq!(count(&next, "is ready to approve"), 1);
    assert_eq!(count(&next, "is ready to approve"), 1);
    assert_eq!(count(&id, "is ready to approve"), 1, "{:?}", accepted());
}

#[test]
fn news_queued_by_an_earlier_version_is_said_as_its_task_stands() {
    let (w, co) = unpiloted();
    let id = its(&w, &co, "Release");
    keep(&w); rest(&w, &co);
    ready(&id); look(&w.socket);
    sw::coordinator::state::change(&co, |c| {
        let mut q = c.arr("queue").to_vec();
        let m = q.iter_mut().find(|m| m.b("news")).expect("queued approval");
        let items: Vec<String> = m.arr("items").iter().map(|i| i.t("said")).collect();
        assert_eq!(items.len(), 1);
        m["items"] = json!(items);
        c.put("queue", q);
        true
    }).unwrap();
    assert!(blocked(&id, "acces"));
    rest(&w, &co);
    assert!(accepted().iter().all(|m| !m.contains("is ready to approve")), "{:?}", accepted());
    assert_eq!(count(&id, "needs the human"), 1);
}

#[test]
fn a_clock_set_back_keeps_the_minutes_waited() {
    let (w, co) = unpiloted();
    let id = its(&w, &co, "Release");
    keep(&w); rest(&w, &co);
    ready(&id); keep(&w); untaken(&w, &co);
    minutes(14); keep(&w); untaken(&w, &co);
    assert_eq!(again(&id), 0);
    minutes(-60); keep(&w); untaken(&w, &co);
    minutes(1); keep(&w); untaken(&w, &co);
    assert_eq!(again(&id), 1, "{:?}", accepted());
}

struct BlockOnHand {
    inner: Rc<dyn Fake>,
    co: Co,
    task: RefCell<Option<String>>,
}
impl Fake for BlockOnHand {
    fn run(&self, args: &[String], input: &str) -> Ran {
        if args.windows(2).any(|a| a[0] == "agent" && a[1] == "get")
            && sw::coordinator::state::get(&self.co).is_some_and(|c| c.arr("queue").iter().any(|m| m.b("news"))) {
            if let Some(id) = self.task.borrow_mut().take() {
                assert!(blocked(&id, "acces"));
                assert_eq!(task(&id).s("stage"), "asks");
                assert_eq!(count(&id, "is ready to approve"), 0);
            }
        }
        self.inner.run(args, input)
    }
    fn kids(&self, pid: i64) -> Vec<i64> { self.inner.kids(pid) }
    fn ask(&self, m: &str, p: &serde_json::Value) -> Result<serde_json::Value, HerdrError> { self.inner.ask(m, p) }
    fn found(&self) -> bool { self.inner.found() }
}

#[test]
fn a_block_while_herdr_is_asked_about_the_coordinator_is_what_is_said() {
    let (w, co) = unpiloted();
    let id = its(&w, &co, "Release");
    keep(&w); rest(&w, &co);
    let wrapped = Rc::new(BlockOnHand { inner: sw::herdr::cli::fake().unwrap(), co: co.clone(), task: RefCell::new(Some(id.clone())) });
    sw::herdr::cli::set_fake(Some(wrapped.clone()));
    ready(&id);
    keep(&w); rest(&w, &co);
    assert!(wrapped.task.borrow().is_none(), "the interleaving was exercised");
    let ready: Vec<Named> = all_named().into_iter().filter(|n| n.tag == tag(&id) && n.event == "is ready to approve").collect();
    assert!(ready.len() == 1 && ready[0].past.as_deref() == Some("needs the human"), "{:?}", accepted());
}

#[test]
fn words_alike_said_before_do_not_stand_for_new_ones() {
    let (w, co) = unpiloted();
    let id = its(&w, &co, "Release");
    let next = its(&w, &co, "Next");
    keep(&w); rest(&w, &co);
    ready(&id); keep(&w);
    assert_eq!(count(&id, "is ready to approve"), 1);
    end_turn(&w, &co); keep(&w);
    set(&id, json!({ "stage": "working" })); keep(&w);
    let (fake, pane) = (w.fake.clone(), pane_of(&co));
    around(|| {}, "lost", move || {
        let mut st = fake.st.borrow_mut();
        for p in st["panes"].as_array_mut().unwrap() {
            if p.s("pane_id") == pane { p["agent"]["status"] = json!("working"); }
        }
    });
    ready(&id); keep(&w);
    end_turn(&w, &co); keep(&w);
    ready(&next); keep(&w); rest(&w, &co);
    assert_eq!(count(&next, "is ready to approve"), 1);
    assert_eq!(count(&id, "is ready to approve"), 2, "{:?}", accepted());
}
/// Autopilot waits for no time of before the machine's clock was set back.
#[test]
fn a_wake_after_the_clock_was_set_back_still_says_its_event() {
    let (w, co) = piloted();
    let id = own(&w, &co, "Release");
    keep(&w); rest(&w, &co);
    minutes(-300); keep(&w);
    merged(&id);
    keep(&w); rest(&w, &co);
    assert_eq!(count(&id, "is merged"), 1, "{:?}", accepted());
}
/// Never taken, nor its two tries: you are told, and it is still given to the program that runs, with no other event.
#[test]
fn news_never_taken_is_given_again_after_you_were_told() {
    let (w, co) = unpiloted();
    let id = its(&w, &co, "Release");
    keep(&w); rest(&w, &co);
    around(|| {}, "lost", || {});
    ready(&id); keep(&w);
    for _ in 0..2 { around(|| {}, "lost", || {}); minutes(15); keep(&w); keep(&w); }
    minutes(15); keep(&w);
    assert!(sw::silent::flagged(&task(&id)) && count(&id, "is ready to approve") == 0, "{:?}", accepted());
    for _ in 0..4 { minutes(15); keep(&w); keep(&w); }
    assert_eq!((count(&id, "is ready to approve"), again(&id)), (1, 0), "{:?}", accepted());
}
/// Autopilot saw it leave and come back before the board's own look did: a new event, said once and as it stands.
#[test]
fn ready_again_between_autopilots_look_and_the_boards_is_a_new_event() {
    let (w, co) = piloted();
    let id = own(&w, &co, "Release");
    keep(&w); rest(&w, &co);
    ready(&id); keep(&w); rest(&w, &co);
    set(&id, json!({ "stage": "working" })); pilot(&w.socket); ready(&id); keep(&w); rest(&w, &co);
    let said: Vec<Named> = all_named().into_iter().filter(|n| n.tag == tag(&id)).collect();
    assert!(said.len() == 2 && said.iter().all(|n| n.past.is_none()), "{:?}", accepted());
}
/// Autopilot took two events of one task before the board's own look: neither is the board's to say.
#[test]
fn two_events_autopilot_took_between_two_looks_are_both_its_own() {
    let (w, co) = piloted();
    let id = own(&w, &co, "Release");
    keep(&w); rest(&w, &co);
    busy(&w, &co);
    ready(&id); pilot(&w.socket); set(&id, json!({ "stage": "asks", "kind": "question" })); pilot(&w.socket);
    keep(&w); rest(&w, &co);
    assert_eq!((count(&id, "is ready to approve"), count(&id, "needs the human")), (1, 1), "{:?}", accepted());
}
