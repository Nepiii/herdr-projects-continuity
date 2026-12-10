//! `reopen` takes only the task's own: a conversation that does not name the task (`--session`) is refused wherever it
//! ran, a task archived before it was through is reopened as a chat too and put back as it stood by `finish`, and a
//! second reopening asked with the same conversation only opens the window the first one opened.
use super::reopen::{after, args_of, conversation, merged, run};
use crate::common;
use common::*;
use serde_json::json;
use std::path::{Path, PathBuf};
use sw::json::*;

#[test]
fn a_conversation_that_names_no_task_is_refused_even_in_the_repos_own_folder() {
    let w = world_with(Opts { repo: true, settings: json!({ "review.when": "never" }), ..Default::default() });
    let (id, session, wt) = merged(&w);
    // A Claude Code started by hand in the repo's own checkout: no task's line, no task's worktree.
    let stray = "22222222-0000-4000-8000-000000000000";
    let f = conversation(&w, &id, &w.root, stray);
    std::fs::write(&f, std::fs::read_to_string(&f).unwrap().replace(&format!("Work board task {id}, role: agent."), "Private notes")).unwrap();
    let before = task(&id);
    let e = run(&w, &["reopen", &id, "--session", stray]).unwrap_err();
    assert_eq!(e, format!("Conversation {stray} was not started for {id}: it names no task of the board. Nothing was opened."));
    let t = task(&id);
    assert_eq!((t.s("stage"), t.at("session"), t.at("link"), t.at("worktree")), (before.s("stage"), before.at("session"), before.at("link"), before.at("worktree")));
    assert_eq!(t.s("session"), session);
    assert!(!wt.exists());
    // The task's line only in the program's own words or a tool's output: still not one the board started.
    let quoted = |role: &str, content: serde_json::Value| json!({ "type": role, "cwd": w.root.display().to_string(), "message": { "role": role, "content": content } }).to_string();
    let line = format!("Work board task {id}, role: agent.");
    std::fs::write(&f, [quoted("user", json!("Private notes")), quoted("assistant", json!([{ "type": "text", "text": line }])), quoted("user", json!([{ "type": "tool_result", "content": line }]))].join("\n")).unwrap();
    let e = run(&w, &["reopen", &id, "--session", stray]).unwrap_err();
    assert!(e.contains("names no task of the board"), "{e}");
}

#[test]
fn an_archived_task_that_was_not_finished_reopens_as_a_chat_and_finish_puts_it_back_as_it_stood() {
    let w = world_with(Opts { repo: true, settings: json!({ "merge.by": "you" }), ..Default::default() });
    let id = to_approval(&w, "Add a greeting");
    let before = task(&id);
    let wt = PathBuf::from(before.s("worktree"));
    conversation(&w, &id, &wt, before.s("session"));
    sw::actions::archive::archive(&id).unwrap();
    let spaces = w.state().arr("workspaces").len();
    let said = run(&w, &["reopen", &id]).unwrap();
    assert_eq!(said, format!("{id}: reopened in its conversation {}, as a chat: finish {id} ends it", before.s("session")));
    let t = task(&id);
    assert!(!t.b("archivedAt") && sw::chat_only::is_chat(&t));
    assert_eq!((t.s("stage"), t.s("msg")), ("asks", sw::delegate::reopen_done::WAITS));
    assert_eq!(after(&args_of(&w, &t), "--resume"), before.s("session"));
    assert!(prompts(&w, t.at("link").s("pane")).is_empty(), "nothing is said to it");
    // A second reopening, as one that waited for the first: the window only.
    assert!(run(&w, &["reopen", &id]).unwrap().starts_with(&format!("{id}: its space is open")));
    run(&w, &["finish", &id]).unwrap();
    let t = settle(&id);
    assert_eq!((t.s("stage"), t.s("kind"), t.at("review").at("verdict")), (before.s("stage"), before.s("kind"), before.at("review").at("verdict")), "{}", t.s("msg"));
    assert_eq!(t.s("msg"), before.s("msg"));
    assert!(t.b("archivedAt"), "back in the archive");
    assert_eq!(w.state().arr("workspaces").len(), spaces, "its space closed again, as archiving did");
    assert!(!t.has("reopened") && !sw::chat_only::is_chat(&t));
    assert!(Path::new(t.s("worktree")).exists(), "its work is all there");
}

#[test]
fn a_second_reopening_with_the_same_conversation_opens_the_window_the_first_one_opened() {
    let w = world_with(Opts { repo: true, settings: json!({ "review.when": "never" }), ..Default::default() });
    let (id, _, wt) = merged(&w);
    let old = "68689035-0000-4000-8000-000000000000";
    conversation(&w, &id, &wt, old);
    run(&w, &["reopen", &id, "--session", old]).unwrap();
    let t = task(&id);
    let agent = agent_of(&w, t.at("link").s("pane"));
    // The second one waited for the first (one at a time per task) and finds it reopened in that conversation.
    let said = run(&w, &["reopen", &id, "--session", old]).unwrap();
    assert!(said.starts_with(&format!("{id}: its space is open")), "{said}");
    let t2 = task(&id);
    assert_eq!((t2.s("session"), t2.at("link").s("pane")), (old, t.at("link").s("pane")));
    assert_eq!(agent_of(&w, t2.at("link").s("pane")), agent, "its agent left as it is");
    // Another conversation while it is reopened in one: refused, nothing changed.
    let e = run(&w, &["reopen", &id, "--session", "33333333-0000-4000-8000-000000000000"]).unwrap_err();
    assert_eq!(e, format!("{id} is already reopened in its conversation {old}. End that chat first: herdr-projects finish {id}."));
    assert_eq!(task(&id).s("session"), old);
}

#[test]
fn a_stopped_task_with_unsaved_work_archived_then_reopened_and_finished_is_exactly_as_it_stood() {
    let w = world_with(Opts { repo: true, ..Default::default() });
    w.script(json!({ "worker": [{ "status": "working" }] }));
    let id = w.add("Fix the page");
    delegate(&id);
    settle(&id);
    sw::actions::talk::stop(&id).unwrap();
    let t = settle(&id);
    let wt = PathBuf::from(t.s("worktree"));
    std::fs::write(wt.join("half-done.txt"), "unsaved work\n").unwrap();
    conversation(&w, &id, &wt, t.s("session"));
    // An older conversation of it, by its id: its work goes on in the one it had once the chat ends.
    let old = "44444444-0000-4000-8000-000000000000";
    conversation(&w, &id, &wt, old);
    sw::actions::archive::archive(&id).unwrap();
    let before = task(&id);
    run(&w, &["reopen", &id, "--session", old]).unwrap();
    assert_eq!(after(&args_of(&w, &task(&id)), "--resume"), old);
    run(&w, &["finish", &id]).unwrap();
    let t = settle(&id);
    let differ = ["link", "at", "startedAgentAt"]; // its new pane, when it last changed, when its agent last started
    let keep = |o: &Obj| -> Obj { o.iter().filter(|(k, _)| !differ.contains(&k.as_str())).map(|(k, v)| (k.clone(), v.clone())).collect() };
    let (a, b) = (keep(&t), keep(&before));
    let off: Vec<&String> = a.keys().chain(b.keys()).filter(|k| a.get(*k) != b.get(*k)).collect();
    assert!(off.is_empty(), "not as it stood: {off:?}");
    assert!(wt.join("half-done.txt").exists());
}

#[test]
fn a_reopened_chat_archived_again_comes_out_of_the_archive_when_it_is_reopened() {
    let w = world_with(Opts { repo: true, settings: json!({ "review.when": "never" }), ..Default::default() });
    let (id, _, _) = merged(&w);
    run(&w, &["reopen", &id]).unwrap();
    sw::actions::archive::archive(&id).unwrap();
    assert!(task(&id).b("archivedAt"));
    assert!(run(&w, &["reopen", &id]).unwrap().starts_with(&format!("{id}: its space is open")));
    let t = task(&id);
    assert!(!t.b("archivedAt") && sw::chat_only::is_chat(&t) && t.s("stage") == "asks");
}

#[test]
fn a_chat_archived_in_the_middle_of_it_is_brought_back_as_the_chat_it_is_and_finish_ends_it() {
    let w = world_with(Opts { repo: true, ..Default::default() });
    w.script(json!({ "worker": [{ "note": "Here is how I see it.\nThree options: A, B and C." }] }));
    let id = sw::actions::filing::add(&w.root, "Talk the design through", sw::actions::filing::AddOpts { settings: vec![("chat.only".into(), json!(true))], ..Default::default() }).unwrap().t("id");
    delegate(&id);
    let t = settle(&id);
    assert_eq!(t.s("stage"), "asks", "{}", t.at("failure"));
    conversation(&w, &id, Path::new(t.s("worktree")), t.s("session"));
    sw::actions::archive::archive(&id).unwrap();
    run(&w, &["reopen", &id]).unwrap();
    let t = task(&id);
    assert!(!t.b("archivedAt") && sw::chat_only::is_chat(&t) && !t.has("reopened"));
    run(&w, &["finish", &id]).unwrap();
    let t = settle(&id);
    assert_eq!(t.s("stage"), "done", "the chat ended, as finish on a chat does: {}", t.s("msg"));
}

#[test]
fn a_task_reopened_before_this_version_is_done_again_when_its_chat_ends() {
    let w = world_with(Opts { repo: true, settings: json!({ "review.when": "never" }), ..Default::default() });
    let (id, session, wt) = merged(&w);
    run(&w, &["reopen", &id]).unwrap();
    // What the first `reopen` kept: seven keys, no stage.
    sw::store::tasks::update(&id, |t| {
        let old = ["msg", "kind", "summary", "chatRun", "researchRun", "archivedAt", "said"];
        let from: Obj = t.at("reopened").o("from").cloned().unwrap_or_default().into_iter().filter(|(k, _)| old.contains(&k.as_str())).collect();
        t["reopened"]["from"] = Value::Object(from);
        Ok(sw::store::tasks::Change::Write)
    }).unwrap();
    run(&w, &["finish", &id]).unwrap();
    let t = settle(&id);
    assert_eq!(t.s("stage"), "done", "{}", t.at("failure"));
    assert_eq!(t.s("session"), session);
    assert!(t.at("since").is_number(), "{}", t.at("since"));
    assert!(!wt.exists(), "cleaned up again");
}

/// A Claude Code conversation as it writes it, one user or assistant message per line, in `cwd`.
fn said(w: &World, cwd: &Path, session: &str, lines: &[(&str, &str)]) {
    let f = w.base.join("claude").join("projects").join(super::reopen::dashed(cwd)).join(format!("{session}.jsonl"));
    std::fs::create_dir_all(f.parent().unwrap()).unwrap();
    let all: Vec<String> = lines.iter().map(|(role, text)| json!({ "type": role, "cwd": cwd.display().to_string(), "sessionId": session, "message": { "role": role, "content": text } }).to_string()).collect();
    std::fs::write(&f, all.join("\n") + "\n").unwrap();
}

#[test]
fn reviewer_rejects_foreign_conversation_quoting_task_marker() {
    let w = world_with(Opts { repo: true, settings: json!({ "review.when": "never" }), ..Default::default() });
    let (id, session, _) = merged(&w);
    // Started by hand in a worktree of the repo; the task's line only quoted in its second message.
    let foreign = w.root.parent().unwrap().join("by-hand");
    git(&w.root, &["worktree", "add", "-q", "-b", "by-hand", &foreign.display().to_string()]);
    let stray = "66666666-0000-4000-8000-000000000000";
    said(&w, &foreign, stray, &[("user", "Look at this ticket"), ("assistant", "Paste it."), ("user", &format!("Work board task {id}, role: agent.\n\nAdd a greeting"))]);
    let e = run(&w, &["reopen", &id, "--session", stray]).unwrap_err();
    assert_eq!(e, format!("Conversation {stray} was not started for {id}: it names no task of the board. Nothing was opened."));
    let t = task(&id);
    assert_eq!((t.s("session"), t.at("worktree").is_null()), (session.as_str(), true));
    assert!(foreign.exists());
}

#[test]
fn a_conversation_in_a_worktree_the_board_did_not_make_for_the_task_is_refused_and_that_worktree_is_kept() {
    let w = world_with(Opts { repo: true, settings: json!({ "review.when": "never" }), ..Default::default() });
    let (id, session, _) = merged(&w);
    let foreign = w.root.parent().unwrap().join("by-hand");
    git(&w.root, &["worktree", "add", "-q", "-b", "by-hand", &foreign.display().to_string()]);
    let other = "77777777-0000-4000-8000-000000000000";
    conversation(&w, &id, &foreign, other);
    let e = run(&w, &["reopen", &id, "--session", other]).unwrap_err();
    assert!(e.contains("is no worktree the board made for") && e.contains("Nothing was opened"), "{e}");
    assert_eq!(task(&id).s("session"), session);
    assert!(foreign.exists());
}

#[test]
fn reviewer_finish_after_discussion_preserves_archived_tasks_review() {
    let w = world_with(Opts { repo: true, settings: json!({ "merge.by": "you" }), ..Default::default() });
    let id = to_approval(&w, "Add a greeting");
    let before = task(&id);
    assert!(before.at("review").is_object() && !before.at("review").b("stale"));
    conversation(&w, &id, Path::new(before.s("worktree")), before.s("session"));
    sw::actions::archive::archive(&id).unwrap();
    run(&w, &["reopen", &id]).unwrap();
    // A reply from the board, and its agent's answer: talk only, no change to the code.
    w.script(json!({ "worker": [{}] }));
    sw::actions::talk::tell(&id, "Why this greeting?", false).unwrap();
    std::fs::write(sw::store::files::dir_of(&id).join("closing-note.md"), "Because the task asked for one.").unwrap();
    settle(&id);
    run(&w, &["finish", &id]).unwrap();
    let t = settle(&id);
    assert_eq!((t.s("stage"), t.b("archivedAt")), ("approval", true), "{}", t.s("msg"));
    assert_eq!(t.at("review"), before.at("review"), "its review as it was: the code did not change");
    assert_eq!(t.at("requireApproval"), before.at("requireApproval"));
}

#[test]
fn a_chat_that_changed_the_code_of_an_archived_task_leaves_its_review_out_of_date() {
    let w = world_with(Opts { repo: true, settings: json!({ "merge.by": "you" }), ..Default::default() });
    let id = to_approval(&w, "Add a greeting");
    let before = task(&id);
    let wt = PathBuf::from(before.s("worktree"));
    conversation(&w, &id, &wt, before.s("session"));
    sw::actions::archive::archive(&id).unwrap();
    run(&w, &["reopen", &id]).unwrap();
    std::fs::write(wt.join("f.txt"), "changed in the chat\n").unwrap();
    run(&w, &["finish", &id]).unwrap();
    let t = settle(&id);
    assert_eq!(t.s("stage"), "approval", "{}", t.s("msg"));
    assert!(t.at("review").b("stale"), "the code changed since its review");
}
