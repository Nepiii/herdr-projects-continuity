//! `herdr-projects reopen <id>` on a finished task (done, dropped, archived): its window again, its agent started in
//! the same conversation (`claude --resume <its id>`), in the folder that conversation ran in, made again when the
//! clean-up removed it; then a chat: its stops wait for you, nothing is reviewed or merged, and `finish` puts the task
//! back as it stood. Refused, with nothing changed, when its conversation is not on this machine.
use crate::common;
use common::*;
use serde_json::json;
use std::path::{Path, PathBuf};
use sw::json::*;

pub(super) fn run(w: &World, argv: &[&str]) -> Result<String, String> {
    let a = sw::cli::flags::parse(&argv.iter().map(|s| s.to_string()).collect::<Vec<_>>());
    let was = std::env::current_dir().unwrap();
    std::env::set_current_dir(&w.root).unwrap();
    let r = sw::cli::flags::refuse_unknown(&a.pos[0], &a).and_then(|_| sw::cli::tasks::command(&a.pos[0], &a));
    std::env::set_current_dir(was).unwrap();
    r.map(|(_, s)| s).map_err(|e| e.msg)
}
pub(super) fn dashed(p: &Path) -> String { std::fs::canonicalize(p).unwrap_or(p.to_path_buf()).display().to_string().chars().map(|c| if c.is_ascii_alphanumeric() { c } else { '-' }).collect() }
/// Claude Code's file of a conversation, as it writes it: under the folder it ran in, every line naming that folder.
pub(super) fn conversation(w: &World, task: &str, cwd: &Path, session: &str) -> PathBuf {
    let f = w.base.join("claude").join("projects").join(dashed(cwd)).join(format!("{session}.jsonl"));
    std::fs::create_dir_all(f.parent().unwrap()).unwrap();
    let line = |role: &str, text: &str| json!({ "type": role, "cwd": cwd.display().to_string(), "sessionId": session, "message": { "role": role, "content": text } }).to_string();
    std::fs::write(&f, format!("{}\n{}\n", line("user", &format!("Work board task {task}, role: agent.\n\nAdd a greeting")), line("assistant", "Done: greet.sh says hello."))).unwrap();
    f
}
pub(super) fn args_of(w: &World, t: &Obj) -> Vec<String> { agent_of(w, t.at("link").s("pane")).arr("args").iter().map(text).collect() }
pub(super) fn after(a: &[String], flag: &str) -> String { a.iter().position(|x| x == flag).map(|i| a[i + 1].clone()).unwrap_or_default() }
/// A task taken to the end: merged, its worktree and branch cleaned up, its conversation kept by Claude Code.
pub(super) fn merged(w: &World) -> (String, String, PathBuf) {
    let id = to_approval(w, "Add a greeting");
    let t = task(&id);
    let (wt, session) = (PathBuf::from(t.s("worktree")), t.t("session"));
    assert!(!session.is_empty(), "the board names its conversation at launch");
    conversation(w, &id, &wt, &session);
    sw::actions::finish_line::approve(&id, None, false).unwrap();
    let t = settle(&id);
    assert_eq!(t.s("stage"), "done", "{}", t.at("failure"));
    assert!(!wt.exists() && t.at("worktree").is_null(), "cleaned up: {}", t.at("worktree"));
    (id, session, wt)
}

#[test]
fn a_merged_and_cleaned_up_task_reopens_in_its_own_conversation_in_its_old_folder_made_again() {
    let w = world_with(Opts { repo: true, settings: json!({ "review.when": "never" }), ..Default::default() });
    let (id, session, wt) = merged(&w);
    let (msg, summary) = (task(&id).t("msg"), task(&id).t("summary"));
    let said = run(&w, &["reopen", &id]).unwrap();
    assert_eq!(said, format!("{id}: reopened in its conversation {session}, as a chat: finish {id} ends it"));
    let t = task(&id);
    // The same conversation, by its id, in the same folder: so Claude Code finds it where it saved it.
    let a = args_of(&w, &t);
    assert_eq!(after(&a, "--resume"), session, "{a:?}");
    assert!(!a.contains(&"--session-id".to_string()), "no new conversation: {a:?}");
    assert_eq!(t.s("session"), session);
    assert!(wt.join(".git").is_file(), "its worktree is there again, at the same path");
    assert_eq!(git(&wt, &["branch", "--show-current"]), t.s("branch"), "on its own branch again, as it was");
    assert_eq!(t.s("worktree"), wt.display().to_string());
    assert_eq!(w.pane_of(&t).s("cwd"), wt.display().to_string());
    assert!(w.base.join("claude/projects").join(dashed(&wt)).join(format!("{session}.jsonl")).exists());
    // Asked again (a second request that waited for the first): it is only opened, its agent left as it is.
    let agent = agent_of(&w, t.at("link").s("pane"));
    assert!(run(&w, &["reopen", &id]).unwrap().starts_with(&format!("{id}: its space is open")));
    assert_eq!(agent_of(&w, task(&id).at("link").s("pane")), agent);
    // Nothing is said to it: it waits for you, as a chat.
    assert!(prompts(&w, t.at("link").s("pane")).is_empty(), "{:?}", prompts(&w, t.at("link").s("pane")));
    assert_eq!((t.s("stage"), t.s("kind"), t.s("msg")), ("asks", "question", sw::delegate::reopen_done::WAITS));
    assert!(sw::chat_only::is_chat(&t));
    // Its rules are a chat's: change nothing, every stop waits for you.
    let rules = read(Path::new(&after(&a, "--append-system-prompt-file")));
    assert!(rules.contains("This task is chat only") && !rules.contains("Your work only counts as done"), "{rules}");
    // A turn of yours: its end waits for you again, nothing is checked, reviewed or merged.
    // (The fake agent finds its task in its first prompt, which a reopened one never had: its note is written here, where
    // its rules say.)
    w.script(json!({ "worker": [{}] }));
    sw::actions::talk::tell(&id, "Why hello?", false).unwrap();
    std::fs::write(sw::store::files::dir_of(&id).join("closing-note.md"), "It says hello because the task asked for a greeting.\nAnything else").unwrap();
    let t = settle(&id);
    assert_eq!((t.s("stage"), t.s("msg")), ("asks", "Anything else"), "{}", t.at("failure"));
    assert!(!t.b("checkFails") && t.at("failure").is_null());
    assert_eq!(t.s("session"), session, "still the same conversation");
    // `finish` ends the chat: the task is done again as it stood, its worktree cleaned up again.
    assert_eq!(run(&w, &["finish", &id]).unwrap(), format!("{id}: ending the chat"));
    let t = settle(&id);
    assert_eq!(t.s("stage"), "done", "{}", t.at("failure"));
    assert_eq!((t.t("msg"), t.t("summary")), (msg, summary));
    assert!(!sw::chat_only::is_chat(&t) && !t.has("reopened"));
    assert!(!t.s("msg").contains("changed the repo"), "{}", t.s("msg"));
    assert!(!wt.exists(), "cleaned up again");
}

#[test]
fn reopen_is_refused_and_changes_nothing_when_its_conversation_is_not_on_this_machine_and_takes_another_one_by_its_id() {
    let w = world_with(Opts { repo: true, settings: json!({ "review.when": "never" }), ..Default::default() });
    let (id, session, wt) = merged(&w);
    std::fs::remove_file(w.base.join("claude/projects").join(dashed(&wt)).join(format!("{session}.jsonl"))).unwrap();
    let before = task(&id);
    let e = run(&w, &["reopen", &id]).unwrap_err();
    assert_eq!(e, format!("Conversation {session} of {id} is not on this machine: claude keeps no file of it. Nothing was opened."));
    let t = task(&id);
    assert_eq!((t.s("stage"), t.at("link"), t.at("worktree")), (before.s("stage"), before.at("link"), before.at("worktree")));
    assert!(!wt.exists());
    // Delegated again since, the task names its new conversation: the old one is reopened by its id.
    let old = "68689035-0000-4000-8000-000000000000";
    conversation(&w, &id, &wt, old);
    run(&w, &["reopen", &id, "--session", old]).unwrap();
    let t = task(&id);
    assert_eq!(after(&args_of(&w, &t), "--resume"), old);
    assert_eq!(t.s("session"), old);
    assert!(wt.join(".git").is_file());
    // A task still under way takes no --session: it is only opened, as going into it is.
    let live = w.add("Another");
    let e = run(&w, &["reopen", &live, "--session", old]).unwrap_err();
    assert!(e.contains("is not finished"), "{e}");
}

#[test]
fn an_archived_task_is_reopened_too_and_goes_back_to_the_archive_when_the_chat_ends() {
    let w = world_with(Opts { repo: true, settings: json!({ "review.when": "never" }), ..Default::default() });
    let (id, session, _) = merged(&w);
    sw::actions::archive::archive(&id).unwrap();
    assert!(task(&id).b("archivedAt"));
    run(&w, &["reopen", &id]).unwrap();
    let t = task(&id);
    assert!(!t.b("archivedAt") && t.s("stage") == "asks");
    assert_eq!(after(&args_of(&w, &t), "--resume"), session);
    run(&w, &["finish", &id]).unwrap();
    let t = settle(&id);
    assert_eq!(t.s("stage"), "done", "{}", t.at("failure"));
    assert!(t.b("archivedAt"), "back in the archive, as it stood");
}

#[test]
fn a_reopening_whose_agent_does_not_start_leaves_the_task_and_the_repo_as_they_were() {
    let w = world_with(Opts { repo: true, settings: json!({ "review.when": "never" }), ..Default::default() });
    let (id, _, wt) = merged(&w);
    let before = task(&id);
    let spaces = w.state().arr("workspaces").len();
    w.patch(|s| s["missing"] = json!(["claude"]));
    assert!(run(&w, &["reopen", &id]).is_err());
    let t = task(&id);
    assert_eq!((t.s("stage"), t.at("link"), t.at("worktree"), t.at("chatRun")), (before.s("stage"), before.at("link"), before.at("worktree"), before.at("chatRun")));
    assert!(!t.has("reopened") || t.at("reopened").is_null(), "{}", t.at("reopened"));
    assert!(!wt.exists(), "the worktree it made is gone again");
    assert!(git(&w.root, &["branch", "--list", before.s("branch")]).is_empty(), "and the branch it made");
    assert_eq!(w.state().arr("workspaces").len(), spaces, "the space it opened is closed again");
    // Once the program is there again, it reopens.
    w.patch(|s| s["missing"] = json!([]));
    run(&w, &["reopen", &id]).unwrap();
    assert_eq!(task(&id).s("stage"), "asks");
}

#[test]
fn a_dropped_task_reopens_and_stays_dropped_when_the_chat_ends() {
    let w = world_with(Opts { repo: true, ..Default::default() });
    w.script(json!({ "worker": [{ "status": "working" }] }));
    let id = w.add("Fix the page");
    delegate(&id);
    let t = settle(&id);
    let wt = PathBuf::from(t.s("worktree"));
    conversation(&w, &id, &wt, t.s("session"));
    sw::actions::filing::report(&id, sw::actions::filing::Report { state: "dropped".into(), own: "agent", msg: "Already fixed on main".into(), ..Default::default() }).unwrap();
    assert_eq!(settle(&id).s("stage"), "asks", "dropped waits for you to end it");
    run(&w, &["finish", &id]).unwrap();
    let t = settle(&id);
    assert_eq!(t.s("stage"), "done", "{}", t.at("failure"));
    let (msg, dropped) = (t.t("msg"), t.at("dropped").clone());
    assert!(dropped.is_object(), "{t:?}");
    run(&w, &["reopen", &id]).unwrap();
    // A turn typed in its own terminal: its end waits for you, as a chat.
    let pane = task(&id).at("link").t("pane");
    set_status(&w, &pane, "working");
    std::fs::write(sw::store::files::dir_of(&id).join("closing-note.md"), "It was fixed by #12.\nAnything else").unwrap();
    w.patch(|s| { let seq = s.i("seq") + 1; s["seq"] = json!(seq); for p in s["panes"].as_array_mut().unwrap() { if p.s("pane_id") == pane { p["agent"]["status"] = json!("idle"); p["agent"]["seq"] = json!(seq); p["agent"]["completion"] = json!(seq); } } });
    on_pane(&w, &pane); // its turn ended: herdr counted it finished
    let t = settle(&id);
    assert_eq!((t.s("stage"), t.s("msg")), ("asks", "Anything else"), "{}", t.at("failure"));
    run(&w, &["finish", &id]).unwrap();
    let t = settle(&id);
    assert_eq!((t.s("stage"), t.t("msg"), t.at("dropped")), ("done", msg, &dropped));
}

#[test]
fn what_a_reopened_chat_changed_is_counted_from_where_it_was_reopened_said_on_its_line_and_kept() {
    let w = world_with(Opts { repo: true, settings: json!({ "review.when": "never" }), ..Default::default() });
    let (id, _, wt) = merged(&w);
    let msg = task(&id).t("msg");
    run(&w, &["reopen", &id]).unwrap();
    std::fs::write(wt.join("notes.txt"), "x\n").unwrap();
    run(&w, &["finish", &id]).unwrap();
    let t = settle(&id);
    assert_eq!(t.s("stage"), "done", "{}", t.at("failure"));
    assert!(t.s("msg").starts_with(&format!("{msg} Chat only, but its agent changed the repo (1 change in the repo)")), "{}", t.s("msg"));
    assert!(wt.join("notes.txt").exists(), "kept, so nothing is lost");
}

#[test]
fn another_tasks_conversation_is_refused_and_its_worktree_is_never_taken() {
    let w = world_with(Opts { repo: true, settings: json!({ "review.when": "never" }), ..Default::default() });
    let (id, _, wt) = merged(&w);
    // Another task, archived with its worktree and conversation still there.
    w.script(json!({ "worker": [{ "status": "working" }] }));
    let other = w.add("Other work");
    delegate(&other);
    let o = settle(&other);
    let owt = PathBuf::from(o.s("worktree"));
    conversation(&w, &other, &owt, o.s("session"));
    let before = task(&id);
    let e = run(&w, &["reopen", &id, "--session", o.s("session")]).unwrap_err();
    assert_eq!(e, format!("Conversation {} is not one of {id}'s: it is {other}'s. Nothing was opened.", o.s("session")));
    let t = task(&id);
    assert_eq!((t.s("stage"), t.at("worktree"), t.at("session")), (before.s("stage"), before.at("worktree"), before.at("session")));
    assert!(owt.exists() && !wt.exists());
    // A conversation that names no task, run in another task's worktree: refused too.
    let stray = "11111111-0000-4000-8000-000000000000";
    let f = conversation(&w, &other, &owt, stray);
    std::fs::write(&f, std::fs::read_to_string(&f).unwrap().replace(&format!("Work board task {other}, role: agent."), "Hello")).unwrap();
    let e = run(&w, &["reopen", &id, "--session", stray]).unwrap_err();
    assert_eq!(e, format!("Conversation {stray} was not started for {id}: it names no task of the board. Nothing was opened."));
    // One that names this task but ran in the other one's worktree: never taken either.
    let there = "55555555-0000-4000-8000-000000000000";
    conversation(&w, &id, &owt, there);
    let e = run(&w, &["reopen", &id, "--session", there]).unwrap_err();
    assert!(e.contains(&format!("is {other}'s worktree")), "{e}");
    assert_eq!(task(&id).at("session"), before.at("session"));
    assert!(owt.exists());
}
