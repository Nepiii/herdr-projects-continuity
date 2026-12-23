//! A conversation that will not start again: `retry --fresh` and `delegate --fresh` start the task's agent in a new one
//! (its session forgotten, same worktree and branch), whose first message has the task, where the work stands and what
//! waited; and the board does so by itself once two resumes in a row on the same conversation ended before they took
//! their text, which the task's details say.
use crate::common;
use common::*;
use serde_json::{json, Value};
use std::path::PathBuf;
use sw::json::*;
use sw::submit::NOT_STARTED;

fn waits() { unsafe { std::env::set_var("HERDR_PROJECTS_READY_MS", "60000"); std::env::set_var("HERDR_PROJECTS_SUBMIT_MS", "0"); } }
fn pass(w: &World) { sw::housekeeping::housekeeping(&w.socket, sw::housekeeping::Force::Yes); }
fn the_agent(w: &World, id: &str) -> Value { agent_of(w, task(id).at("link").s("pane")) }
fn last_start(w: &World) -> String { calls(w).into_iter().filter(|c| c.starts_with("agent start")).last().unwrap_or_default() }
fn drain() { flush(); sw::runner::drain_jobs(&|job, id, extra| { sw::jobs::run_job(job, id, extra); flush(); }); }
fn exits(w: &World) { w.patch(|s| { for p in s["panes"].as_array_mut().unwrap() { p["agent"] = Value::Null; } }); }
/// Its program ends with these words typed into its box, never taken: the task fails as not started.
fn ends_with_words(w: &World, id: &str, words: &str) {
    w.patch(|s| s["swallow"] = json!(1));
    sw::actions::talk::tell(id, words, false).unwrap();
    exits(w);
    for _ in 0..3 { pass(w); settle(id); }
}
/// Claude Code's saved conversation for the task's session, so that its next start resumes it.
fn saved_conversation(id: &str) -> PathBuf {
    let t = task(id);
    let real = std::fs::canonicalize(t.s("worktree")).unwrap().display().to_string();
    let dir = PathBuf::from(std::env::var("CLAUDE_CONFIG_DIR").unwrap()).join("projects").join(real.chars().map(|c| if c.is_ascii_alphanumeric() { c } else { '-' }).collect::<String>());
    std::fs::create_dir_all(&dir).unwrap();
    let file = dir.join(format!("{}.jsonl", t.s("session")));
    std::fs::write(&file, format!("{}\n", json!({ "type": "user", "message": { "role": "user", "content": "Work board task" }, "timestamp": sw::clock::iso(sw::clock::now() - 3_600_000) }))).unwrap();
    file
}
/// A task at work on its first turn, with a description, a commit on its branch and a last message.
fn at_work(title: &str) -> (World, String) {
    let w = world_with(Opts { repo: true, settings: json!({ "review.when": "never", "worker.agent": "claude" }), ..Default::default() });
    waits();
    w.script(json!({ "worker": [{ "status": "working" }, { "status": "working" }, { "status": "working" }, { "status": "working" }] }));
    let id = w.add(title);
    sw::actions::filing::describe(&id, "THE TASK'S OWN DESCRIPTION").unwrap();
    delegate(&id);
    settle(&id);
    let wt = PathBuf::from(task(&id).s("worktree"));
    std::fs::write(wt.join("half.txt"), "half\n").unwrap();
    git(&wt, &["add", "half.txt"]); git(&wt, &["commit", "-qm", "HALF OF THE WORK"]);
    sw::store::tasks::patch(&id, |t| { t.put("said", "I WAS HALFWAY"); }).unwrap();
    (w, id)
}
fn assert_fresh_first_message(w: &World, id: &str, old: &str, waited: &str) {
    let t = task(id);
    assert!(t.b("session") && t.s("session") != old, "a new conversation: {} after {old}", t.s("session"));
    let start = last_start(w);
    assert!(!start.contains("--resume") && start.contains(&format!("--session-id {}", t.s("session"))), "{start}");
    let first = the_agent(w, id).arr("prompts").last().map(text).unwrap_or_default();
    for want in [&format!("Work board task {id}, role: agent."), "THE TASK'S OWN DESCRIPTION", "could not be resumed", "HALF OF THE WORK", "Pull request: none yet.", "I WAS HALFWAY", waited] {
        assert!(first.contains(want), "{want:?} missing from:\n{first}");
    }
    assert!(!t.b("freshPending") && t.s("stage") == "working" && t.at("failure").s("stage") != "send", "{t:?}");
}

#[test]
fn retry_fresh_starts_the_agent_in_a_new_conversation_told_the_task_where_the_work_stands_and_what_waited() {
    let (w, id) = at_work("Fresh retry");
    let (old, branch, wt) = (task(&id).t("session"), task(&id).t("branch"), task(&id).t("worktree"));
    saved_conversation(&id);
    ends_with_words(&w, &id, "WORDS IT NEVER TOOK");
    assert_eq!((task(&id).t("stage"), row(&id).t("note")), ("failed".into(), NOT_STARTED.to_string()));
    let said = sw::actions::fresh::retry_fresh(&id).unwrap();
    assert!(said.msg.contains("in a new conversation"), "{}", said.msg);
    assert_eq!(task(&id).t("msg"), sw::delegate::fresh::STARTING);
    settle(&id);
    assert_fresh_first_message(&w, &id, &old, "WORDS IT NEVER TOOK");
    let t = task(&id);
    assert_eq!((t.t("branch"), t.t("worktree")), (branch, wt), "same branch, same worktree");
    let d = sw::actions::finish_line::details(&id).unwrap();
    assert_eq!((d.at("freshStart").s("why"), d.at("freshStart").b("auto"), d.at("freshStart").s("session")), (sw::actions::fresh::ASKED, false, old.as_str()));
}

#[test]
fn delegate_fresh_starts_a_stopped_task_in_a_new_conversation() {
    let (w, id) = at_work("Fresh delegate");
    let old = task(&id).t("session");
    saved_conversation(&id);
    ends_with_words(&w, &id, "LEFT FOR THE NEXT ONE");
    sw::actions::start::delegate_with(&id, vec![], sw::after::Wait { fresh: true, ..Default::default() }).unwrap();
    settle(&id);
    assert_fresh_first_message(&w, &id, &old, "LEFT FOR THE NEXT ONE");
    assert_eq!(task(&id).at("freshStart").s("why"), "asked for with delegate --fresh");
}

#[test]
fn two_resumes_in_a_row_that_end_before_their_text_start_a_new_conversation_by_themselves() {
    let (w, id) = at_work("Resume ends");
    let old = task(&id).t("session");
    saved_conversation(&id);
    // Its first program, not a resume: that it ended counts for nothing.
    ends_with_words(&w, &id, "THE INSTRUCTION");
    assert!(task(&id).at("resumeEnded").is_null());
    // Retry resumes the conversation, and its program ends at once. The board resumes it once more by itself, right then
    // (no reminder, nobody's retry: real tasks waited 15 minutes for one); it ends again, and it starts anew.
    let at = sw::clock::now();
    sw::clock::set(Some(at));
    sw::actions::finish_line::retry(&id).unwrap();
    for n in 1..=2 {
        w.patch(|s| s["swallow"] = json!(1));
        drain();
        assert!(task(&id).at("sent").is_object(), "typed, not taken yet: {:?}", task(&id));
        assert!(last_start(&w).contains(&format!("--resume {old}")), "{}", last_start(&w));
        exits(&w);
        for _ in 0..3 { pass(&w); }
        if n == 1 {
            let t = task(&id);
            assert_eq!((t.t("stage"), t.t("msg"), t.at("resumeEnded").i("n"), t.b("unsent")), ("working".into(), sw::delegate::fresh::RESUMING.to_string(), 1, true));
        }
    }
    sw::clock::set(None);
    settle(&id);
    assert_fresh_first_message(&w, &id, &old, "THE INSTRUCTION");
    let d = sw::actions::finish_line::details(&id).unwrap();
    let f = d.at("freshStart");
    assert!(f.b("auto") && f.s("session") == old && f.s("why").contains("ended 2 times in a row before it took its text"), "{f}");
    assert!(task(&id).at("resumeEnded").is_null());
}

/// The program can end before herdr ever sees it: that counts as the same.
#[test]
fn resumes_that_end_as_they_start_come_to_a_new_conversation_too() {
    let (w, id) = at_work("Resume never up");
    let old = task(&id).t("session");
    saved_conversation(&id);
    ends_with_words(&w, &id, "THE INSTRUCTION");
    w.patch(|s| s["quitsWith"] = json!({ "claude": "nothing to reopen" }));
    sw::actions::finish_line::retry(&id).unwrap();
    for _ in 0..4 { drain(); pass(&w); }
    // Two resumes, then a new conversation, which does not start either: that is said.
    let f = task(&id).at("freshStart").clone();
    assert!(f.b("auto") && f.s("session") == old, "{f}");
    assert_eq!((task(&id).t("stage"), task(&id).at("failure").t("title")), ("failed".into(), "Could not restart the agent".to_string()));
    let n = calls(&w).iter().filter(|c| c.starts_with("agent start") && c.contains("--resume")).count();
    // It starts again: retry goes on in the new conversation, with the text nobody took.
    w.patch(|s| s["quitsWith"] = Value::Null);
    sw::actions::finish_line::retry(&id).unwrap();
    settle(&id);
    assert_eq!(calls(&w).iter().filter(|c| c.starts_with("agent start") && c.contains("--resume")).count(), n);
    assert_fresh_first_message(&w, &id, &old, "THE INSTRUCTION");
}

/// Nor does it matter whether the words were typed in before it ended.
#[test]
fn resumes_that_end_before_the_words_are_typed_come_to_a_new_conversation_too() {
    let (w, id) = at_work("Resume gone");
    let old = task(&id).t("session");
    saved_conversation(&id);
    ends_with_words(&w, &id, "THE INSTRUCTION");
    w.patch(|s| s["endsFirst"] = json!(2));
    sw::actions::finish_line::retry(&id).unwrap();
    for _ in 0..4 { drain(); pass(&w); }
    settle(&id);
    assert_fresh_first_message(&w, &id, &old, "THE INSTRUCTION");
}

#[test]
fn retry_fresh_refuses_a_task_whose_merge_is_armed_and_takes_back_the_approval_to_merge() {
    let (_w, id) = at_work("Fresh merge");
    sw::store::tasks::patch(&id, |t| { t.put("stage", "merging"); t.put("autoMerge", true); t.put("mergeIntent", json!({ "approvedAt": 1 })); }).unwrap();
    let e = sw::actions::fresh::retry_fresh(&id).err().expect("refused while its merge is armed");
    assert!(e.msg.contains("merge"), "{}", e.msg);
    assert_eq!((task(&id).t("stage"), task(&id).b("autoMerge")), ("merging".into(), true));
    sw::store::tasks::patch(&id, |t| { t.put("stage", "approval"); t.put("autoMerge", false); }).unwrap();
    sw::actions::fresh::retry_fresh(&id).unwrap();
    let t = task(&id);
    assert!(t.at("mergeIntent").is_null() && t.b("requireApproval") && t.s("stage") == "working", "{t:?}");
}

#[test]
fn a_second_fresh_start_hands_on_what_the_first_one_never_took() {
    let (w, id) = at_work("Fresh twice");
    let old = task(&id).t("session");
    ends_with_words(&w, &id, "WORDS IT NEVER TOOK");
    // The new conversation's program ends before it takes its first message: retry --fresh again.
    w.patch(|s| s["swallow"] = json!(1));
    sw::actions::fresh::retry_fresh(&id).unwrap();
    drain();
    assert!(task(&id).at("sent").b("first"));
    exits(&w);
    for _ in 0..3 { pass(&w); }
    assert_eq!((task(&id).t("stage"), task(&id).at("unsent").b("first")), ("failed".into(), true));
    let mid = task(&id).t("session");
    sw::actions::fresh::retry_fresh(&id).unwrap();
    settle(&id);
    assert_fresh_first_message(&w, &id, &mid, "WORDS IT NEVER TOOK");
    assert_ne!(task(&id).t("session"), old);
    let first = the_agent(&w, &id).arr("prompts").last().map(text).unwrap_or_default();
    assert_eq!(first.matches("could not be resumed").count(), 1, "the old first message is not nested in the new one:\n{first}");
}

#[test]
fn a_fresh_start_after_a_first_start_that_never_took_its_text_hands_on_the_messages_that_went_with_it() {
    let (w, id) = at_work("Fresh after first");
    // Its program is started anew with a message from its inbox in its first prompt, and ends before it takes it.
    sw::store::inbox::queue_text(&id, "FROM THE INBOX", Default::default()).unwrap();
    sw::store::tasks::patch(&id, |t| { t.put("session", serde_json::Value::Null); }).unwrap();
    w.patch(|s| { s["swallow"] = json!(1); for p in s["panes"].as_array_mut().unwrap() { p["agent"] = serde_json::Value::Null; } });
    sw::runner::spawn_runner("restart", &id, &[]);
    drain();
    assert!(task(&id).at("sent").b("first"), "{:?}", task(&id).at("sent"));
    exits(&w);
    for _ in 0..3 { pass(&w); }
    assert!(task(&id).at("unsent").b("first"));
    let mid = task(&id).t("session");
    sw::actions::fresh::retry_fresh(&id).unwrap();
    settle(&id);
    assert_fresh_first_message(&w, &id, &mid, "FROM THE INBOX");
}
