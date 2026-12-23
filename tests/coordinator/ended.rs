//! A coordinator whose program ends before it reads what was sent: the message waits again and is not said to be sent;
//! two resumes in a row of one conversation that end so start a new one, with the same settings, told in the chat, what
//! was never read after it, in order and once; and one that does not start even so says why on the board.
use crate::common;
use common::board::open;
use common::*;
use serde_json::{json, Value};
use sw::coordinator::{arrive::{self, Arrival}, co::Co, look::look, pump::tick, requests::send, state};
use sw::json::*;
use super::coord_world;

pub(super) fn drain() { flush(); sw::runner::drain_jobs(&|job, id, extra| { sw::jobs::run_job(job, id, extra); flush(); }); }
pub(super) fn get(w: &World) -> Obj { state::get(&w.socket).unwrap_or_default() }
pub(super) fn say(w: &World, text: &str) -> Obj { send(&w.root, text, false, "", &w.socket).unwrap() }
pub(super) fn id_of(c: &Obj) -> String { c.arr("queue").last().unwrap().t("id") }
pub(super) fn co(w: &World) -> Co { Co::top(&w.socket) }
pub(super) fn starts(w: &World) -> Vec<String> { calls(w).into_iter().filter(|c| c.starts_with("agent start")).collect() }
pub(super) fn prompts(w: &World) -> Vec<String> { w.state().arr("panes").iter().find(|p| p.at("agent").is_object()).map(|p| p.at("agent").arr("prompts").iter().map(text).collect()).unwrap_or_default() }
fn queued(w: &World) -> Vec<String> { get(w).arr("queue").iter().map(|m| m.t("said")).collect() }
pub(super) fn exits(w: &World) { w.patch(|s| { for p in s["panes"].as_array_mut().unwrap() { p["agent"] = Value::Null; } }); }
pub(super) fn steps(w: &World, list: Value) { w.script(json!({ "coordinator": list })); }
fn ticks(w: &World) { for s in ["coordinator-default", "coordinator-arrive-default"] { let _ = std::fs::remove_file(sw::store::marks::stamp_file(s)); } tick(&w.socket); drain(); }
/// A coordinator with a conversation to come back to, its program ended since.
fn asleep() -> World {
    let w = coord_world();
    sw::store::settings::change::set_value("coordinator.agent", &json!("claude/claude-haiku-5-5"), &sw::store::settings::lookup::Scope::you()).unwrap();
    steps(&w, json!([{ "said": "Hello." }]));
    say(&w, "hello"); drain();
    exits(&w);
    w
}

#[test]
fn two_resumes_that_end_before_they_read_start_a_new_conversation_with_what_was_never_read_in_order_and_once() {
    let w = asleep();
    let (old, run) = (get(&w).t("session"), get(&w).at("run").clone());
    steps(&w, json!([{ "exit": true }, { "exit": true }, { "said": "Understood." }, { "said": "One." }, { "said": "Two." }]));
    say(&w, "UNREAD ONE"); say(&w, "UNREAD TWO"); drain();
    let st = starts(&w);
    assert_eq!(st.len(), 4, "{st:?}");
    assert!(st[1..3].iter().all(|s| s.contains(&format!("--resume {old}"))), "{st:?}");
    let c = get(&w);
    assert!(c.b("session") && c.s("session") != old && st[3].contains(&format!("--session-id {}", c.s("session"))), "{st:?}");
    assert!(st[3].contains("claude-haiku-5-5"));
    assert_eq!(c.at("run"), &run, "the same role and settings");
    let p = prompts(&w);
    assert!(p[0].starts_with("Board: your earlier conversation would not start again") && !p[0].contains("UNREAD"), "{p:?}");
    assert_eq!(p[1..].to_vec(), vec!["UNREAD ONE", "UNREAD TWO"]);
    assert!(c.arr("queue").is_empty() && c.arr("given").is_empty() && !c.b("error"), "{c:?}");
    assert_eq!(c.arr("where").iter().map(|x| x.t("said")).collect::<Vec<_>>(), vec!["hello", "UNREAD ONE", "UNREAD TWO"]);
    let f = c.at("freshStart");
    assert!(f.b("auto") && f.s("session") == old && f.s("why").contains("ended 2 times in a row"), "{f}");
    // The chat says it, as the board's words.
    let v = look(&w.socket);
    assert!(v.talk.iter().any(|m| m.you && m.text.starts_with("Board: your earlier conversation")), "{:?}", v.talk);
    assert_eq!((v.queue, v.last.as_str()), (0, "UNREAD TWO"));
    // Its next restart goes on in the new one.
    exits(&w); steps(&w, json!([{ "said": "Three." }])); say(&w, "three"); drain();
    assert!(starts(&w).last().unwrap().contains(&format!("--resume {}", c.s("session"))));
}

#[test]
fn one_resume_that_ends_is_resumed_again_at_once_and_a_message_read_starts_the_count_again() {
    let w = asleep();
    let old = get(&w).t("session");
    for words in ["first words", "other words"] {
        steps(&w, json!([{ "exit": true }, { "said": "Read." }]));
        say(&w, words); drain();
        assert_eq!(prompts(&w), vec![words]);
        assert_eq!(get(&w).s("session"), old);
        assert!(get(&w).at("resumeEnded").is_null() && get(&w).at("freshStart").is_null());
        exits(&w);
    }
}

#[test]
fn a_program_that_ends_as_it_reopens_its_conversation_counts_too_and_one_that_never_starts_is_reported_with_the_reason() {
    let w = asleep();
    let old = get(&w).t("session");
    w.patch(|s| s["quitsWith"] = json!({ "claude": "ACCOUNT CHANGED: nothing to reopen" }));
    let id = id_of(&say(&w, "KEEP ME")); drain();
    let st = starts(&w);
    assert_eq!(st.len(), 4, "two resumes, then a new conversation: {st:?}");
    assert!(st[2].contains("--resume") && !st[3].contains("--resume"));
    assert!(matches!(arrive::arrival(&co(&w), &id), Arrival::Failed(_)));
    assert_eq!(queued(&w), vec!["KEEP ME"], "kept, without the board's line for a conversation that is not");
    assert_eq!(get(&w).s("session"), old, "the old conversation was not why: the next try reopens it");
    let mut s = open(&w.root, 34);
    assert!(s.text().contains("It could not be started:"), "{}", s.text());
    // It does not try by itself for ever.
    ticks(&w); assert_eq!(starts(&w).len(), 4);
    // Once it can start, the next message takes the waiting one along.
    w.patch(|s| s["quitsWith"] = Value::Null);
    steps(&w, json!([{ "said": "a" }, { "said": "b" }]));
    say(&w, "AND ME"); drain();
    assert_eq!(prompts(&w), vec!["KEEP ME", "AND ME"]);
    assert!(starts(&w).last().unwrap().contains(&format!("--resume {old}")));
    assert!(!get(&w).b("error"));
}

#[test]
fn one_that_ends_in_a_new_conversation_too_says_so_on_the_board_and_to_the_sender() {
    let w = asleep();
    steps(&w, json!([{ "exit": true }, { "exit": true }, { "exit": true }]));
    let c = say(&w, "NEVER READ"); drain();
    assert_eq!(starts(&w).len(), 4, "{:#?}\n{:?}\n{}", calls(&w).iter().map(|c| c.chars().take(230).collect::<String>()).collect::<Vec<_>>(), get(&w), read(&state::dir_of(&w.socket).join("start.log")));
    let e = get(&w).t("error");
    assert!(e.contains("ended before it read what was sent, also in a new conversation"), "{e}");
    assert_eq!(queued(&w), vec!["NEVER READ"]);
    let said = arrive::told(&co(&w), &c, 0).unwrap_err().msg;
    assert!(said.starts_with("Queued for the Coordinator, but not delivered: its program ended") && said.contains("The message is kept"), "{said}");
    let log = read(&state::dir_of(&w.socket).join("start.log"));
    assert_eq!(log.matches("ended before it read what was sent").count(), 3, "{log}");
}

#[test]
fn a_message_is_sent_only_once_it_arrived_and_till_then_the_sender_sees_it_wait() {
    let w = coord_world();
    steps(&w, json!([{ "said": "Hello." }, { "said": "Read." }]));
    say(&w, "hello"); drain();
    // Its box keeps the words, whatever is pressed: typed in is not sent.
    w.patch(|s| { s["swallow"] = json!(1); s["deaf"] = json!(99); });
    let c = say(&w, "IN THE BOX");
    assert!(arrive::told(&co(&w), &c, 0).unwrap().starts_with("queued for the Coordinator, not arrived yet: "));
    drain();
    assert!(matches!(arrive::arrival(&co(&w), &id_of(&c)), Arrival::Failed(_)));
    let v = look(&w.socket);
    assert_eq!((v.queue, v.waiting.clone()), (1, vec!["IN THE BOX".to_string()]));
    let a = sw::cli::flags::parse(&["coordinator".to_string()]);
    let status = sw::cli::tasks::command("coordinator", &a).unwrap().1;
    assert!(status.contains("not arrived yet: \"IN THE BOX\""), "{status}");
    // You press enter in it: now it arrived.
    w.patch(|s| s["deaf"] = json!(0));
    let pane = get(&w).t("pane");
    sw::herdr::Herdr::new(Some(w.socket.clone())).agent_keys(&pane, &["enter"]).unwrap();
    ticks(&w);
    assert_eq!(arrive::told(&co(&w), &c, 0).unwrap(), "sent to the Coordinator");
    assert_eq!(look(&w.socket).queue, 0);
}

#[test]
fn words_typed_into_a_turn_wait_again_when_its_program_ends_before_it_reads_them() {
    let w = coord_world();
    steps(&w, json!([{ "said": "Hello." }, { "said": "At it.", "status": "working" }]));
    say(&w, "hello"); say(&w, "long work"); drain();
    w.patch(|s| s["swallow"] = json!(1));
    let c = say(&w, "MEANWHILE"); drain();
    assert!(matches!(arrive::arrival(&co(&w), &id_of(&c)), Arrival::Waits(why) if why.contains("in a turn")));
    exits(&w);
    steps(&w, json!([{ "said": "Read." }]));
    ticks(&w); ticks(&w);
    assert_eq!(prompts(&w), vec!["MEANWHILE"], "once, and nothing it had read again");
    assert!(starts(&w).last().unwrap().contains("--resume"));
    assert_eq!(arrive::arrival(&co(&w), &id_of(&c)), Arrival::Arrived);
}

#[test]
fn a_stop_keeps_what_was_never_read_and_starts_nothing() {
    let w = coord_world();
    steps(&w, json!([{ "said": "Hello." }, { "said": "At it.", "status": "working" }]));
    say(&w, "hello"); say(&w, "long work"); drain();
    w.patch(|s| s["swallow"] = json!(1));
    say(&w, "MEANWHILE"); drain();
    let n = starts(&w).len();
    sw::coordinator::requests::stop(&w.socket).unwrap(); drain();
    ticks(&w);
    assert_eq!((starts(&w).len(), queued(&w)), (n, vec!["MEANWHILE".to_string()]));
    assert!(get(&w).b("stopped") && !get(&w).b("error"));
}

#[test]
fn an_autopilot_wake_its_program_never_took_goes_in_again_and_counts_once() {
    let w = asleep();
    let reasons = vec![json!({ "why": "on" })];
    state::change(&w.socket, |c| {
        let mut ap = obj(json!({ "on": true, "since": 1 }));
        sw::autopilot::wake::queue(c, &mut ap, "Autopilot: Turned on", &reasons);
        c.put("autopilot", Value::Object(ap)); true
    }).unwrap();
    steps(&w, json!([{ "exit": true }, { "said": "Awake." }]));
    sw::coordinator::requests::kick(&w.socket); drain();
    assert_eq!(prompts(&w).len(), 1);
    assert!(prompts(&w)[0].starts_with("Autopilot: Turned on"));
    let ap = get(&w).at("autopilot").clone();
    assert_eq!((ap.i("woke"), ap.arr("wakes").len(), ap.at("wake").b("typedAt")), (1, 1, true), "{ap}");
}

#[test]
fn a_program_that_ends_before_the_words_can_be_typed_counts_the_same() {
    let w = asleep();
    let old = get(&w).t("session");
    w.patch(|s| s["endsFirst"] = json!(2));
    steps(&w, json!([{ "said": "Understood." }, { "said": "Read." }]));
    say(&w, "NOT EVEN TYPED"); drain();
    let p = prompts(&w);
    assert!(p.len() == 2 && p[0].starts_with("Board: your earlier conversation") && p[1] == "NOT EVEN TYPED", "{p:?}");
    assert_ne!(get(&w).s("session"), old);
    assert_eq!(get(&w).arr("where").len(), 2);
}

#[test]
fn words_that_never_show_in_its_conversation_are_said_to_sit_unsent_and_wait_again_if_its_program_ends() {
    let w = coord_world();
    steps(&w, json!([{ "said": "Hello." }, {}, { "said": "Read." }]));
    say(&w, "hello"); drain();
    // herdr's counters move, but its conversation never holds the words.
    let c = say(&w, "ONLY REDRAWN"); drain();
    assert!(matches!(arrive::arrival(&co(&w), &id_of(&c)), Arrival::Waits(_)));
    ticks(&w);
    sw::clock::advance(4 * 60_000);
    ticks(&w);
    assert_eq!(get(&w).s("error"), sw::status_words::COORDINATOR_UNSENT);
    exits(&w);
    ticks(&w); ticks(&w);
    assert_eq!(prompts(&w), vec!["ONLY REDRAWN"]);
    assert!(!get(&w).b("error") && look(&w.socket).queue == 0);
}

#[test]
fn a_command_of_the_programs_own_is_no_message_that_never_arrived() {
    let w = coord_world();
    steps(&w, json!([{ "said": "Hello." }, {}]));
    say(&w, "hello"); drain();
    let c = say(&w, "/compact"); drain();
    ticks(&w); sw::clock::advance(4 * 60_000); ticks(&w);
    assert_eq!(arrive::arrival(&co(&w), &id_of(&c)), Arrival::Arrived);
    assert!(!get(&w).b("error"), "{}", get(&w).s("error"));
}
