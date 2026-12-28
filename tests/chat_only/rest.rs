//! A chat whose agent answered and asks nothing is at rest: no question, no needs you, no word to a coordinator,
//! no notification, no reminder, no automation; the conversation stays open and only the human ends it. A question, a
//! declared block, a permission and a lost login are told as before; a chat saved as a question by an older version
//! rests once it is read.
use crate::common;
use common::pilot::{end_turn, in_pane, minutes, pilot_world, tick};
use common::*;
use serde_json::{json, Value};
use sw::board::keys::key_name;
use sw::coordinator::co::Co;
use sw::json::*;
use super::{add_chat, rules_of, run};

/// The last words of three real chats that were told to the coordinator for nothing, their names left out.
const ENDED: [&str; 3] = [
    "The only possible gap is time I can't see, such as calls or testing away from these sessions. If you had some, send me the day and the hours.",
    "Les écrans : en attente (DEMO-7). L'agent prendra des captures de toutes les pages avant de les modifier, pour comparer ensuite.",
    "La carte est lancée sous son ticket, et tu n'as rien à faire pour l'instant.",
];
fn set(id: &str, v: Value) { sw::store::tasks::set(id, v).unwrap(); }
fn chat(w: &World, title: &str, says: &str) -> String {
    w.script(json!({ "worker": [{ "note": says }] }));
    let id = add_chat(w, title);
    delegate(&id);
    settle(&id);
    id
}
/// Its row as it stands, and everything that would tell someone of it says nothing.
fn rests(id: &str) {
    let (t, r) = (task(id), row(id));
    assert_eq!((t.s("stage"), t.s("kind")), ("asks", "rest"), "{t:?}");
    assert_eq!((r.s("state"), sw::shown::states::standing(&r).as_str(), sw::shown::states::needs_you(&r)), ("idle", "at rest", false), "{r:?}");
    assert_eq!((sw::notify::event_of(&t), sw::coordinator::task_news::news_of(&t)), ("", ""));
    assert_eq!((sw::autopilot::care::need_of(&t, true), sw::autopilot::all::need(&t)), (None, None));
    assert!(!sw::automations::events::marks_of(&t).iter().any(|m| m.starts_with("needs-you")), "{:?}", sw::automations::events::marks_of(&t));
    assert!(!t.at("measured").b("request"), "no request is counted: {}", t.at("measured"));
    let e = sw::flow::sidebar_entry::entry_of(&r, "", sw::clock::now());
    assert_eq!(e.waiting, "");
    let args = sw::flow::sidebar::pane_args(&e, "").join(" ");
    assert!(args.contains("--display-agent at rest") && !args.contains("needs you"), "{args}");
}
fn waits(id: &str, kind: &str) {
    let (t, r) = (task(id), row(id));
    assert_eq!((r.s("state"), r.s("kind"), sw::shown::states::group_of(&r)), ("blocked", kind, "needs you"), "{r:?}");
    assert_eq!((sw::notify::event_of(&t), sw::coordinator::task_news::news_of(&t)), ("needs you", "needs you"));
    assert_eq!(sw::flow::sidebar_entry::entry_of(&r, "", sw::clock::now()).waiting, "jean");
}
fn look(w: &World) {
    sw::coordinator::task_news::news_tick(&w.socket, &sw::autopilot::limits::board_tasks());
    sw::escalate::pass(&w.socket, &sw::flow::live::board(true), sw::clock::now());
    tick(w);
}

#[test]
fn a_finished_answer_rests_tells_nobody_stays_open_and_a_reply_starts_its_agent_again() {
    let w = world_with(Opts { repo: true, ..Default::default() });
    for says in ENDED {
        let id = chat(&w, "Bloc 3", &format!("Voilà ce que j'ai trouvé.\n\n{says}"));
        assert_eq!(task(&id).s("msg"), says, "its row keeps the agent's last line");
        rests(&id);
    }
    let id = chat(&w, "Think it through", ENDED[0]);
    // The board: its own words, no count under Needs you, and the ways on are there.
    let mut b = common::board::open(&w.root, 40);
    b.s.sel = id.clone(); b.load();
    let text = b.screen(150).join("\n");
    assert_eq!(b.s.show_n[sw::board::update::shows::NEEDS], 0, "{text}");
    assert!(text.contains("at rest") && text.contains(&format!("{} end the chat (it asks first)", key_name("yes"))) && !text.contains("asks you"), "{text}");
    // Your words start its next turn, and that one's end rests again.
    let was = prompts(&w, task(&id).at("link").s("pane")).len();
    w.script(json!({ "worker": [{ "note": "Noted: two hours on Monday." }] }));
    sw::actions::talk::tell(&id, "Two hours on Monday.", false).unwrap();
    assert_eq!(task(&id).s("stage"), "working");
    let t = settle(&id);
    assert!(prompts(&w, t.at("link").s("pane")).len() > was);
    assert_eq!(t.s("msg"), "Noted: two hours on Monday.");
    rests(&id);
    // Only you end it.
    assert_eq!(run(&w, &["finish", &id]), format!("{id}: ending the chat"));
    assert_eq!((settle(&id).s("stage"), task(&id).s("msg")), ("done", "Noted: two hours on Monday."));
}

#[test]
fn a_coordinator_hears_nothing_of_a_chat_at_rest_and_hears_a_question_and_a_declared_block() {
    let w = pilot_world();
    let top = Co::top(&w.socket);
    common::pilot::news_on(&top);
    sw::coordinator::requests::send(&w.root, "hello", false, "", top.clone()).unwrap();
    tick(&w); end_turn(&w, &top); tick(&w);
    let said = || common::pilot::prompts_of(&w, &top).into_iter().filter(|p| p.starts_with("Board:")).collect::<Vec<_>>();
    look(&w);
    let mut ids = vec![];
    for says in ENDED { let id = chat(&w, "Bloc 3", says); set(&id, json!({ "coordinator": "main" })); ids.push(id); }
    look(&w); minutes(6); look(&w); minutes(60 * 24); look(&w);
    assert!(said().is_empty(), "{:?}", said());
    // A question it ends on, then a block it declares.
    let asks = chat(&w, "Sand", "Both hold.\nSand or pebbles?");
    set(&asks, json!({ "coordinator": "main" }));
    waits(&asks, "question");
    look(&w); end_turn(&w, &top); minutes(6); look(&w); end_turn(&w, &top);
    let n = said().len();
    assert!(n > 0 && said().iter().any(|s| s.contains("(Sand)")) && !said().iter().any(|s| s.contains("Bloc 3")), "{:?}", said());
    in_pane(&w, &task(&ids[0]).at("link").t("pane"));
    run(&w, &["report", &ids[0], "--state", "blocked", "--motif", "regle-metier", "--msg", "I need the day before I go on.", "--question", "Which day?", "--suggest", "Monday.", "--pourquoi", "The sheet closes tonight."]);
    in_pane(&w, "");
    settle(&ids[0]);
    waits(&ids[0], "question");
    look(&w); minutes(6); look(&w);
    assert!(said().len() > n && said()[n..].iter().any(|s| s.contains("(Bloc 3)")), "{:?}", said());
}

#[test]
fn a_permission_it_asks_for_and_a_login_it_lost_are_told_as_before() {
    let w = world_with(Opts { repo: true, ..Default::default() });
    let id = chat(&w, "Talk", "Here is what I would do.");
    sw::actions::filing::report(&id, sw::actions::filing::Report { state: "blocked".into(), motif: Some("irreversible".into()), msg: "May I delete the old export".into(), own: "agent", ..Default::default() }).unwrap();
    settle(&id);
    waits(&id, "permission");
    // Its turn left nothing to read, and its screen says why.
    w.script(json!({ "worker": [{ "note": null, "screen": "Not logged in · Please run /login\n" }] }));
    let out = add_chat(&w, "Logged out");
    delegate(&out);
    let t = settle(&out);
    assert_eq!((t.s("stage"), t.at("failure").s("title")), ("failed", "Needs a login"), "{t:?}");
    waits_login(&out);
}
fn waits_login(id: &str) { let r = row(id); assert_eq!((r.s("state"), r.s("kind")), ("blocked", "auth"), "{r:?}"); }

#[test]
fn a_chat_saved_as_a_question_by_an_older_version_rests_and_its_agent_is_left_alone() {
    let w = world_with(Opts { repo: true, ..Default::default() });
    let mut ids = vec![];
    for says in ENDED {
        let id = chat(&w, "Older", says);
        // As the version before wrote it, with what an answered question of an earlier turn left on it.
        set(&id, json!({ "kind": "question", "blocked": { "at": 5, "n": 1, "kind": "question", "msg": "Which day?" }, "question": { "text": "Which day?", "msg": "Which day?" }, "suggest": { "text": "Monday", "msg": "Which day?" } }));
        ids.push(id);
    }
    let (agents, panes) = (starts(&w).len(), ids.iter().map(|id| task(id).at("link").t("pane")).collect::<Vec<_>>());
    for id in &ids { assert_eq!((row(id).s("state"), sw::notify::event_of(&task(id))), ("idle", "")); }
    sw::housekeeping::housekeeping(&w.socket, sw::housekeeping::Force::Yes);
    for id in &ids { settle(id); rests(id); }
    assert_eq!(starts(&w).len(), agents, "no agent started");
    assert_eq!(ids.iter().map(|id| task(id).at("link").t("pane")).collect::<Vec<_>>(), panes);
    // Still a wait: a real question, a block it declared, one recorded for it, a failure; and any task that is no chat.
    let kept = |v: Value| { let mut all = json!({ "stage": "asks", "kind": "question", "blocked": null, "question": null, "failure": null }); for (k, x) in v.as_object().unwrap() { all[k] = x.clone(); } set(&ids[0], all); assert_eq!(row(&ids[0]).s("state"), "blocked", "{v}"); };
    kept(json!({ "msg": "Sand or pebbles?" }));
    kept(json!({ "msg": "I need the day.", "blocked": { "at": 5, "n": 1, "kind": "question", "msg": "I need the day." } }));
    kept(json!({ "msg": "I need the day.", "question": { "text": "Which day?", "msg": "I need the day." } }));
    kept(json!({ "msg": "A conflict with main waits for you", "failure": { "title": "Conflict with main" } }));
    let plain = w.add("Fix the page");
    set(&plain, json!({ "stage": "asks", "kind": "question", "msg": "Done with that." }));
    assert_eq!(row(&plain).s("state"), "blocked");
}

#[test]
fn its_agent_is_told_that_a_finished_answer_rests_and_how_to_ask() {
    let w = world_with(Opts { repo: true, ..Default::default() });
    let id = chat(&w, "Talk", "Hello.");
    let rules = rules_of(&w, &task(&id));
    assert!(rules.contains("the conversation rests and nobody is told") && rules.contains("A question you cannot go on without, a permission or a login") && rules.contains("--state blocked"), "{rules}");
    assert!(!rules.contains("Every stop of yours waits for the human") && !rules.contains("you need no command to say that you wait"), "{rules}");
}

#[test]
fn a_dialog_that_opens_on_a_chat_at_rest_is_told_even_when_herdr_never_said_working_and_rest_comes_back_once_it_is_gone() {
    let w = world_with(Opts { repo: true, ..Default::default() });
    let id = chat(&w, "Talk", "All done.");
    rests(&id);
    let pane = task(&id).at("link").t("pane");
    set_status(&w, &pane, "blocked");
    let told = || { waits(&id, "question"); assert_eq!(row(&id).s("note"), sw::chat_rest::DIALOG); };
    told();
    // It stays so for as long as the dialog is there, whatever pass looks at it.
    minutes(10);
    sw::housekeeping::housekeeping(&w.socket, sw::housekeeping::Force::Yes);
    told();
    // Closed with nothing said: at rest again, its last line as it was.
    set_status(&w, &pane, "idle");
    rests(&id);
    assert_eq!(row(&id).s("note"), "All done.");
}

#[test]
fn details_tells_a_chat_at_rest_from_one_that_asks() {
    let w = world_with(Opts { repo: true, ..Default::default() });
    let kind = |says: &str| sw::actions::finish_line::details(&chat(&w, "Talk", says)).unwrap().at("task").t("kind");
    assert_eq!((kind("All done."), kind("A or B?")), ("rest".to_string(), "question".to_string()));
}
