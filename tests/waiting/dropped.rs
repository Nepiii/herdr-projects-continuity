//! An agent whose work ends with nothing for a human to do (`report --state dropped`): nothing is checked, reviewed,
//! pushed or merged, and nothing is closed: the task waits under needs you with its reason, its space kept, until the
//! human (or a coordinator) ends it with `finish`, which cleans it up; a later `tell` starts it again. Only the task's
//! own agent may say it, and only with a reason.
use crate::common;
use common::*;
use serde_json::{json, Value};
use std::path::Path;
use sw::actions::filing::{report, Report};
use sw::json::*;
use sw::shown::states::needs_you;

fn line(file: &Path, o: Value) { use std::io::Write; let mut f = std::fs::OpenOptions::new().create(true).append(true).open(file).unwrap(); writeln!(f, "{o}").unwrap(); }
fn prompt(file: &Path, at: i64, text: &str) { line(file, json!({ "type": "user", "uuid": format!("u{at}"), "timestamp": sw::clock::iso(at), "message": { "role": "user", "content": text } })); }
fn says(file: &Path, at: i64, text: &str) { line(file, json!({ "type": "assistant", "uuid": format!("a{at}"), "timestamp": sw::clock::iso(at), "message": { "id": format!("msg_{at}"), "role": "assistant", "stop_reason": "end_turn", "content": [{ "type": "text", "text": text }] } })); }
fn pane(w: &World, id: &str, status: &str) {
    let p = task(id).at("link").t("pane");
    w.patch(|s| { let seq = s.i("seq") + 1; s["seq"] = json!(seq); for x in s["panes"].as_array_mut().unwrap() { if x.s("pane_id") == p { x["agent"]["status"] = json!(status); x["agent"]["seq"] = json!(seq); x["agent"]["completion"] = json!(seq); } } });
    on_pane(w, &p);
}
fn reported(id: &str, file: &Path) { sw::turn::turn_ended(id, "agent", "tok", 0, &[json!({ "session_id": "s1", "transcript_path": file.display().to_string() }).to_string()]); }
fn space_open(w: &World, id: &str) -> bool { let ws = task(id).at("link").t("workspace"); !ws.is_empty() && w.state().arr("workspaces").iter().any(|x| x.s("workspace_id") == ws) }
fn at_work(w: &World, title: &str) -> String {
    w.script(json!({ "worker": [{ "status": "working" }] }));
    let id = sw::actions::filing::add(&w.root, title, Default::default()).unwrap().t("id");
    delegate(&id);
    assert_eq!(settle(&id).s("stage"), "working");
    id
}
fn drop_it(id: &str, own: &'static str, msg: &str) -> sw::err::Res<sw::store::tasks::Task> { report(id, Report { state: "dropped".into(), msg: msg.into(), own, ..Default::default() }) }

#[test]
fn a_dropped_task_waits_under_needs_you_with_its_space_kept_and_a_later_tell_starts_it_again() {
    let w = world();
    w.script(json!({ "worker": [{ "status": "working" }] }));
    let id = sw::actions::filing::add(&w.root, "Login fails on Safari", Default::default()).unwrap().t("id");
    delegate(&id);
    assert_eq!(settle(&id).s("stage"), "working");
    sw::store::marks::set_token(&id, "agent", "tok", 0).unwrap();
    let file = w.base.join("conversation.jsonl");
    prompt(&file, sw::clock::now() - 60000, "Go on.");
    // It finds nothing to do, says so, and its turn ends.
    let why = "Not reproduced on Safari 19: the login works";
    let t = drop_it(&id, "agent", why).unwrap();
    assert_eq!((t.s("stage"), t.s("summary"), t.at("dropped").s("msg")), ("asks", why, why));
    says(&file, sw::clock::now() + 1, "Nothing to fix.");
    pane(&w, &id, "done"); reported(&id, &file);
    let t = settle(&id);
    assert_eq!(t.s("stage"), "asks", "{}", t.at("failure"));
    assert_eq!(t.s("summary"), why);
    assert_eq!(t.s("msg"), format!("Dropped: {why}"));
    // Nothing checked, reviewed, pushed or merged, and nothing closed: it waits under needs you, and you are told.
    assert!(t.at("check").is_null() && t.arr("reviews").is_empty() && !t.b("pr") && !t.b("mergedAt"), "{t:?}");
    assert!(t.at("tidy").is_null() && !t.b("cleaned") && Path::new(t.s("worktree")).exists(), "{t:?}");
    assert!(space_open(&w, &id));
    assert_eq!(sw::notify::event_of(&t), "needs you");
    let r = row(&id);
    assert!(needs_you(&r), "{r:?}");
    // A later word from you starts it again.
    w.script(json!({ "worker": [{ "status": "working" }] }));
    let a = sw::cli::flags::parse(&["tell", &id, "It fails on Safari 18, not 19."].map(String::from));
    sw::cli::tasks::command("tell", &a).unwrap_or_else(|e| panic!("tell: {}", e.msg));
    let t = settle(&id);
    assert_eq!(t.s("stage"), "working", "{}", t.at("failure"));
    assert!(t.at("dropped").is_null(), "{}", t.at("dropped"));
    assert_eq!(row(&id).s("state"), "working");
    let pane_id = task(&id).at("link").t("pane");
    assert!(prompts(&w, &pane_id).iter().any(|p| p.contains("Safari 18")), "{:?}", prompts(&w, &pane_id));
}

#[test]
fn only_the_tasks_own_agent_drops_it_and_only_with_a_reason() {
    let w = world();
    w.script(json!({ "worker": [{ "status": "working" }] }));
    let id = sw::actions::filing::add(&w.root, "Check the export", Default::default()).unwrap().t("id");
    delegate(&id);
    assert_eq!(settle(&id).s("stage"), "working");
    let e = drop_it(&id, "", "nothing to do").unwrap_err().msg;
    assert!(e.contains("own agent") && e.contains("--state done"), "{e}");
    let e = drop_it(&id, "reviewer", "nothing to do").unwrap_err().msg;
    assert!(e.contains("you review"), "{e}");
    let e = drop_it(&id, "agent", "  ").unwrap_err().msg;
    assert!(e.contains("--msg"), "{e}");
    assert_eq!(task(&id).s("stage"), "working");
    // Done already: nothing to drop.
    drop_it(&id, "agent", "Already fixed by HP-12").unwrap();
    let e = drop_it(&id, "agent", "again").unwrap_err().msg;
    assert!(e.contains("dropped already") && e.contains("waits for the human"), "{e}");
}

#[test]
fn dropped_is_final_its_agents_later_ready_or_blocked_is_refused_until_the_human_writes() {
    let w = world();
    w.script(json!({ "worker": [{ "status": "working" }] }));
    let id = sw::actions::filing::add(&w.root, "Check the export", Default::default()).unwrap().t("id");
    delegate(&id);
    assert_eq!(settle(&id).s("stage"), "working");
    drop_it(&id, "agent", "Decided in HP-12 already").unwrap();
    for state in ["blocked", "ready"] {
        let e = report(&id, Report { state: state.into(), motif: (state == "blocked").then(|| "irreversible".into()), msg: "Need your OK".into(), own: "agent", ..Default::default() }).unwrap_err().msg;
        assert!(e.contains("was dropped") && e.contains("Decided in HP-12 already") && e.contains("starts it again"), "{state}: {e}");
        let t = task(&id);
        assert_eq!((t.s("stage"), t.at("dropped").s("msg")), ("asks", "Decided in HP-12 already"), "{state}");
    }
}

#[test]
fn an_attempt_of_several_cannot_be_dropped_and_its_rules_do_not_say_it() {
    let w = world();
    w.script(json!({ "worker": [{ "status": "working" }] }));
    let id = sw::actions::filing::add(&w.root, "Try it twice", Default::default()).unwrap().t("id");
    delegate_with(&id, json!({ "attempts.by": 2 }));
    let a = sw::store::attempts::attempt_id(&id, "a");
    assert_eq!(settle(&a).s("stage"), "working", "{}", task(&a).at("failure"));
    let e = drop_it(&a, "agent", "nothing to do").unwrap_err().msg;
    assert!(e.contains("attempt"), "{e}");
    assert!(!sw::delegate::rules::rules(&task(&a)).contains("--state dropped"));
    assert!(sw::delegate::rules::rules(&task(&id)).contains("--state dropped"));
}

#[test]
fn finish_ends_a_dropped_task_done_with_its_reason_and_cleans_it_up() {
    let w = world();
    let id = at_work(&w, "Check the export");
    let tree = task(&id).t("worktree");
    drop_it(&id, "agent", "Decided in HP-12 already").unwrap();
    pane(&w, &id, "done");
    assert_eq!(settle(&id).s("stage"), "asks");
    assert!(space_open(&w, &id));
    let said = sw::actions::finish_line::finish_anyway(&id).unwrap();
    assert!(said.msg.contains("dropped"), "{}", said.msg);
    let t = settle(&id);
    assert_eq!((t.s("stage"), t.s("msg"), t.at("dropped").s("msg")), ("done", "Dropped: Decided in HP-12 already", "Decided in HP-12 already"));
    assert!(t.b("cleaned") && !Path::new(&tree).exists(), "{t:?}");
    assert!(!space_open(&w, &id));
    // Ended now: the agent's later word is still refused.
    let e = report(&id, Report { state: "ready".into(), own: "agent", ..Default::default() }).unwrap_err().msg;
    assert!(e.contains("was dropped"), "{e}");
}

#[test]
fn the_yes_key_on_a_dropped_task_ends_it() {
    let w = world();
    let id = at_work(&w, "Check the export");
    drop_it(&id, "agent", "No request").unwrap();
    let mut b = common::board::open(&w.root, 40);
    b.s.sel = id.clone(); b.load();
    assert!(b.text().contains("end this task: done, as its agent dropped it"), "{}", b.text());
    b.press(&[&sw::board::keys::key_name("yes")]);
    assert_eq!(settle(&id).s("stage"), "done");
}

#[test]
fn a_sessions_finish_or_done_is_refused_and_a_coordinators_ends_the_task() {
    let w = world();
    let id = at_work(&w, "Check the export");
    drop_it(&id, "agent", "No request").unwrap();
    sw::who_speaks::set_terminal(Some(false));
    let e = sw::actions::finish_line::finish_anyway(&id).unwrap_err().msg;
    assert!(e.contains("not finished") && e.contains("only the human, or a coordinator"), "{e}");
    let e = report(&id, Report { state: "done".into(), ..Default::default() }).unwrap_err().msg;
    assert!(e.contains("not marked done"), "{e}");
    sw::who_speaks::set_terminal(Some(true));
    assert_eq!(task(&id).s("stage"), "asks");
    { let _co = sw::who_speaks::from_afar("coordinator"); sw::actions::finish_line::finish_anyway(&id).unwrap(); }
    assert_eq!(settle(&id).s("stage"), "done");
}
