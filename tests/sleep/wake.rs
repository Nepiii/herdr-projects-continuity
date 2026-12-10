//! What wakes a sleeping agent: anything that talks to it. Your reply, the watcher's `herdr-projects tell`, Ctrl+Y (the
//! answer it suggests), Ctrl+L (yes), a review sent back, a turn of the board's own: each opens its space again on its
//! worktree and starts its program in the same conversation (`--resume`), with the words, and nothing is lost of what
//! the board's own turn carries.
use crate::common;
use common::*;
use serde_json::json;
use sw::json::*;

/// A task whose agent asked (`kind`) and was put to sleep.
fn asleep(w: &World, kind: &str, suggest: &str) -> String {
    let (id, _) = super::waiting_with(w, kind, suggest);
    super::rest_for(w, super::HOUR + 60000);
    assert!(task(&id).b("asleep"), "{:?}", task(&id));
    w.script(json!({ "worker": [{ "status": "working" }] }));
    id
}
/// It is awake: in a space of its own again, its program started on the same conversation, and given `words`.
fn woke(w: &World, id: &str, words: &str) -> Obj {
    let t = settle(id);
    assert!(!t.b("asleep") && t.at("link").b("pane"), "{t:?}");
    assert!(super::open(w, t.at("link").s("workspace")), "{:?}", w.state().at("workspaces"));
    let a: Vec<String> = agent_of(w, t.at("link").s("pane")).arr("args").iter().map(text).collect();
    assert_eq!(a.iter().position(|x| x == "--resume").map(|i| a[i + 1].as_str()), Some("s1"), "{a:?}");
    let sent = prompts(w, t.at("link").s("pane"));
    assert!(sent.iter().any(|m| m.contains(words)), "{sent:?}");
    t
}

#[test]
fn your_reply_and_the_watcher_s_tell_wake_it_in_the_same_conversation() {
    let w = world_with(Opts { repo: true, ..Default::default() });
    let id = asleep(&w, "question", "");
    let said = sw::actions::talk::reply(&id, "CSV, with semicolons.", "you").unwrap();
    assert!(said.msg.contains("asleep: waking it"), "{}", said.msg);
    assert_eq!(woke(&w, &id, "CSV, with semicolons.").s("stage"), "working");
    // a wait for someone else, and the watcher's command when Alex answers
    let id = asleep(&w, "other", "");
    let a = sw::cli::flags::parse(&["tell", &id, "Alex says: CSV."].map(String::from));
    sw::cli::tasks::command("tell", &a).unwrap_or_else(|e| panic!("tell: {}", e.msg));
    woke(&w, &id, "Alex says: CSV.");
}

#[test]
fn ctrl_y_and_ctrl_l_wake_it_with_their_answer() {
    let w = world_with(Opts { repo: true, ..Default::default() });
    let id = asleep(&w, "question", "CSV");
    let mut b = common::board::open(&w.root, 40);
    b.s.sel = id.clone(); b.load();
    b.press(&["ctrl+y"]);
    woke(&w, &id, "CSV");
    // it asks for your OK: yes is "Yes, go ahead."
    let id = asleep(&w, "permission", "");
    let mut b = common::board::open(&w.root, 40);
    b.s.sel = id.clone(); b.load();
    b.press(&["ctrl+l"]);
    woke(&w, &id, "Yes, go ahead.");
}

#[test]
fn a_turn_of_the_board_s_own_wakes_it_and_keeps_what_that_turn_carries() {
    let w = world_with(Opts { repo: true, ..Default::default() });
    let id = asleep(&w, "question", "");
    sw::store::tasks::update(&id, |t| { t.put("reviewRounds", 2); Ok(sw::store::tasks::Change::Write) }).unwrap();
    // what a review sent back by itself, a conflict with main or a failed check hands the agent
    sw::flow::send::send_own(&id, "The review found two things to fix.", "review", true, Obj::new(), 0).unwrap();
    let t = task(&id);
    assert!(!t.b("asleep") && t.at("expectedWake").s("reason") == "review" && t.at("expectedWake").b("keepIntent"), "{t:?}");
    assert_eq!((t.s("stage"), t.i("reviewRounds")), ("working", 2), "its counters are as for an agent that never slept");
    woke(&w, &id, "The review found two things to fix.");
}

#[test]
fn a_sleeping_task_called_done_is_cleaned_up_without_its_old_space() {
    let w = world_with(Opts { repo: true, settings: json!({ "review.when": "never" }), ..Default::default() });
    let id = asleep(&w, "question", "");
    let wt = task(&id).t("worktree");
    sw::actions::filing::report(&id, sw::actions::filing::Report { state: "done".into(), ..Default::default() }).unwrap();
    let c = settle(&id);
    assert!(!c.b("asleep") && c.s("stage") == "done" && !std::path::Path::new(&wt).exists(), "{c:?}");
}

#[test]
fn a_decision_wakes_a_sleeping_agent_and_leaves_the_wait_open_until_prompt_acceptance() {
    let w = world_with(Opts { repo: true, ..Default::default() });
    let (id, _) = super::waiting(&w, "question");
    common::pilot::ok(&["report", &id, "--state", "blocked", "--motif", "regle-metier",
        "--question", "Use the export?", "--suggest", "Use it.", "--pourquoi", "It is complete."]);
    super::rest_for(&w, super::HOUR + 60000);
    let asleep = task(&id);
    assert!(asleep.b("asleep"));
    let question = asleep.at("question").clone();
    let task_id = id.clone();
    common::agents::ON_PROMPT.with(|f| *f.borrow_mut() = Some(Box::new(move || {
        let at_prompt = task(&task_id);
        assert_eq!(at_prompt.s("stage"), "asks");
        assert!(!at_prompt.b("answeredQuestion"));
    })));
    w.script(json!({ "worker": [{ "status": "working" }] }));
    let done = sw::board::job::run(sw::board::job::Job::Decision { id: id.clone(), text: "Use it.".into(), question });
    assert!(done.ok, "{done:?}");
    let t = task(&id);
    assert!(!t.b("asleep"));
    assert_eq!(t.s("session"), asleep.s("session"));
    assert_eq!(t.at("answeredQuestion").s("text"), "Use the export?");
    assert!(prompts(&w, t.at("link").s("pane")).iter().any(|m| m.contains("Message de Jean :\n> Use it.")));
}
