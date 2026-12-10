//! Your correction of a choice (`choix corriger <id> <n> <text>`): sent to the agent of an open task, a new task for a
//! finished one, and said to the open tasks that wait for the corrected one (`--after`).
use super::{as_agent, commit, note, noted, EX4};
use crate::common;
use common::pilot::{cli, in_pane, ok, refused};
use common::*;
use serde_json::{json, Value};
use sw::json::*;
use sw::store::inbox::pending_text;
use sw::store::tasks::{list, patch, ListOpts};

pub const WORDS: &str = "Non : garde EX4.\nLa règle 3 ne vise que l'annexe.";
fn listed() -> usize { cli(&["choix", "--json"]).unwrap().0.as_array().unwrap().len() }
pub fn relu(id: &str) -> Value { noted(id)[0].at("relu").clone() }
pub fn told(w: &World, id: &str) -> Vec<String> { prompts(w, &task(id).at("link").t("pane")) }
pub fn queued(id: &str) -> String { pending_text(id).iter().map(|m| m.t("text")).collect::<Vec<_>>().join("\n") }
fn all() -> Vec<String> { list(ListOpts { include_archived: true, ..Default::default() }).iter().map(|t| t.t("id")).collect() }
pub fn after(x: &str, id: &str) { patch(x, |t| { t.put("after", json!([id])); }).unwrap(); }
/// A task at work with one choice, in its own commit; the commands that follow are yours.
pub fn chose(w: &World) -> (String, String) {
    let (id, tree) = as_agent(w);
    let sha = commit(&tree, "ex4.md", &format!("Réécrire EX4\n\nChoix: {id}#1"));
    note(&id, &["--commit", &sha]);
    in_pane(w, "");
    (id, sha)
}
/// Another task, its agent at work.
pub fn working(w: &World, title: &str) -> String {
    w.script(json!({ "worker": [{ "status": "working" }, { "status": "working" }] }));
    let id = w.add(title);
    delegate(&id);
    assert_eq!(settle(&id).s("stage"), "working");
    id
}
fn whole(id: &str, sha: &str, text: &str) {
    for x in [WORDS, EX4, "oui", "EX4 contredit la règle 3", sha, "git revert", id] { assert!(text.contains(x), "{x}: {text}"); }
}

#[test]
fn the_correction_of_an_open_tasks_choice_goes_to_its_agent_as_yours_with_the_commit_and_the_line_leaves_the_list() {
    let w = world();
    let (id, sha) = chose(&w);
    let before = all();
    let said = ok(&["choix", "corriger", &short(&id), "1", WORDS]);
    assert!(said.contains("sent"), "{said}");
    let sent = told(&w, &id).pop().unwrap();
    whole(&id, &sha, &sent);
    let by = sw::store::said_by::senders(&id).of(&[(sent.as_str(), sw::clock::now())]);
    assert_eq!(by, vec![sw::status_words::who::YOU]);
    assert_eq!(listed(), 0);
    let r = relu(&id);
    assert_eq!((r.s("reponse"), r.s("texte"), r.s("par")), ("corriger", WORDS, sw::store::files::me().as_str()));
    assert!(r.i("at") > 0);
    assert_eq!((task(&id).s("stage"), all()), ("working", before));
    // Said on the panel with your words; a second answer is refused, and sends nothing.
    let mut b = common::board::open(&w.root, 60);
    let rec = b.s.current().unwrap().clone();
    let panel = sw::board::view::panel::panel(&mut b.s, &b.theme, &rec, 200, true, 0).iter().map(|l| l.text()).collect::<Vec<_>>().join("\n");
    assert!(panel.contains("corriger") && panel.contains("garde EX4") && panel.contains("annexe"), "{panel}");
    let n = told(&w, &id).len();
    for bad in [vec!["choix", "corriger", &id, "1", "again"], vec!["choix", "ok", &id, "1"]] { assert!(refused(&bad).contains("already")); }
    assert_eq!((told(&w, &id).len(), relu(&id)), (n, r));
}

#[test]
fn your_correction_takes_back_a_ready_and_a_yes_as_any_message_of_yours() {
    let w = world();
    let id = to_approval(&w, "To approve");
    patch(&id, |t| { t.put("choix", json!([{ "n": 1, "of": t.s("id"), "question": EX4, "option": "oui", "pourquoi": "EX4 contredit la règle 3", "commit": null, "at": 1 }])); }).unwrap();
    ok(&["choix", "corriger", &id, "1", WORDS]);
    let t = task(&id);
    assert_eq!(t.s("stage"), "working");
    assert!(t.b("requireApproval") && told(&w, &id).pop().unwrap().contains("changes no file"));
}

#[test]
fn the_correction_of_a_merged_tasks_choice_is_a_new_task_of_the_same_repo_with_a_new_agent_and_the_old_one_stays_done() {
    let w = world_with(Opts { repo: true, settings: json!({ "review.when": "never" }), ..Default::default() });
    w.script(json!({ "worker": [step(1), { "status": "working" }] }));
    let id = to_approval(&w, "Change the skill");
    let sha = git(std::path::Path::new(task(&id).s("worktree")), &["rev-parse", "HEAD"]);
    patch(&id, |t| { t.put("choix", json!([{ "n": 1, "of": t.s("id"), "question": EX4, "option": "oui", "pourquoi": "EX4 contredit la règle 3", "commit": sha, "at": 1 }])); }).unwrap();
    ok(&["approve", &id]);
    let done = settle(&id);
    assert!(done.s("stage") == "done" && done.b("cleaned"), "{}", done.at("failure"));
    let said = ok(&["choix", "corriger", &id, "1", WORDS]);
    let new = all().into_iter().find(|x| *x != id).expect("a new task");
    let t = settle(&new);
    assert!(said.contains(&new) || said.contains(&short(&new)), "{said}");
    assert_eq!((t.s("repo"), t.s("stage")), (done.s("repo"), "working"));
    whole(&id, &sha, t.s("description"));
    for x in ["Change the skill", done.s("mergeCommit")] { assert!(!x.is_empty() && t.s("description").contains(x), "{x}: {}", t.s("description")); }
    whole(&id, &sha, &told(&w, &new)[0]);
    assert_eq!(t.at("corrects"), &json!({ "id": id, "n": 1 }));
    assert_eq!(relu(&id).s("tache"), new);
    assert_eq!(listed(), 0);
    let mut after = task(&id);
    after.put("choix", done.at("choix").clone());
    assert_eq!(after, done, "only the answer is on the old task");
    // The old commit is still one git can revert, from the new worktree.
    assert_eq!(git(std::path::Path::new(t.s("worktree")), &["cat-file", "-t", &sha]), "commit");
}

#[test]
fn proof_the_board_does_not_resume_the_conversation_of_a_cleaned_up_done_task() {
    let w = world_with(Opts { repo: true, settings: json!({ "review.when": "never" }), ..Default::default() });
    w.script(json!({ "worker": [step(1), { "status": "working" }] }));
    let id = to_approval(&w, "Ends");
    ok(&["approve", &id]);
    assert!(settle(&id).b("cleaned"));
    let old = task(&id).t("session");
    let file = sw::agents::homes::claude_home().join("projects").join("kept").join(format!("{old}.jsonl"));
    std::fs::create_dir_all(file.parent().unwrap()).unwrap();
    std::fs::write(&file, "{}\n").unwrap();
    assert!(sw::delegate::resumable(&task(&id)), "its conversation is there");
    ok(&["tell", &id, "Go on."]);
    let t = settle(&id);
    let args: Vec<String> = agent_of(&w, t.at("link").s("pane")).arr("args").iter().map(text).collect();
    println!("session before: {old}\nargs of the agent started again: {args:?}");
    assert!(!args.iter().any(|a| a == "--resume") && t.s("session") != old, "{args:?}");
}

#[test]
fn proof_a_done_task_whose_agent_is_still_there_is_itself_reopened_by_a_message_and_a_correction_leaves_it_done() {
    let w = world_with(Opts { repo: true, settings: json!({ "workspace.cleanup": false }), ..Default::default() });
    let (id, _) = chose(&w);
    patch(&id, |t| { t.put("stage", "done"); }).unwrap();
    let (pane, session, n) = (task(&id).at("link").t("pane"), task(&id).t("session"), told(&w, &id).len());
    ok(&["choix", "corriger", &id, "1", WORDS]);
    let t = settle(&relu(&id).t("tache"));
    assert_eq!((task(&id).s("stage"), told(&w, &id).len()), ("done", n));
    assert!(t.at("link").s("pane") != pane && t.s("session") != session);
    ok(&["tell", &id, "Go on."]);
    println!("tell: stage {}, same pane {}, same session {}", task(&id).s("stage"), task(&id).at("link").s("pane") == pane, task(&id).s("session") == session);
    assert_eq!((task(&id).s("stage"), task(&id).at("link").t("pane"), task(&id).t("session")), ("working", pane, session));
}

#[test]
fn the_open_tasks_after_the_corrected_one_are_told_and_the_done_the_archived_and_the_others_are_not() {
    let w = world();
    let (id, _) = chose(&w);
    let after = |x: &str| { patch(x, |t| { t.put("after", json!([id])); }).unwrap(); };
    let (at_work, other) = (working(&w, "At work"), working(&w, "Other"));
    let (todo, waits, done, put_away) = (w.add("To do"), w.add("Waits"), w.add("Done"), w.add("Put away"));
    for x in [&at_work, &todo, &waits, &done, &put_away] { after(x); }
    delegate(&waits);
    assert_eq!(task(&waits).s("stage"), "after");
    patch(&done, |t| { t.put("stage", "done"); }).unwrap();
    ok(&["archive", &put_away]);
    let quiet = [&done, &put_away, &other].map(|x| (x.clone(), task(x), prompts(&w, &task(x).at("link").t("pane")).len()));
    let said = ok(&["choix", "corriger", &id, "1", WORDS]);
    for x in [&at_work, &todo, &waits] { assert!(said.contains(&short(x)) || said.contains(x.as_str()), "{said}"); }
    for text in [told(&w, &at_work).pop().unwrap(), queued(&todo), queued(&waits)] { assert!(text.contains(WORDS) && text.contains(EX4) && text.contains(&short(&id)), "{text}"); }
    // The one that waits still does, the one nobody delegated still is to do.
    assert_eq!((task(&waits).s("stage"), task(&todo).s("stage")), ("after", "todo"));
    for (x, was, n) in quiet {
        assert_eq!((task(&x), prompts(&w, &was.at("link").t("pane")).len(), queued(&x).is_empty()), (was, n, true), "{x}");
        assert!(!read(&sw::store::files::dir_of(&x).join("runner.log")).contains("refused"));
    }
    // It is in the first prompt of the one that waited.
    w.script(json!({ "worker": [{ "status": "working" }] }));
    patch(&id, |t| { t.put("stage", "done"); }).unwrap();
    sw::housekeeping::housekeeping(&w.socket, sw::housekeeping::Force::Yes);
    assert_eq!(settle(&waits).s("stage"), "working");
    assert!(told(&w, &waits)[0].contains(WORDS));
}

#[test]
fn the_tasks_after_a_done_one_are_told_and_one_that_cannot_be_told_undoes_nothing() {
    let w = world();
    let (id, _) = chose(&w);
    let (a, b) = (working(&w, "Works on it"), working(&w, "Waits for a pick"));
    for x in [&a, &b] { patch(x, |t| { t.put("after", json!([id])); }).unwrap(); }
    patch(&b, |t| { t.put("stage", "pick"); }).unwrap();
    patch(&id, |t| { t.put("stage", "done"); }).unwrap();
    let said = ok(&["choix", "corriger", &id, "1", WORDS]);
    assert!(told(&w, &a).pop().unwrap().contains(WORDS));
    assert!(said.contains("ajoutée à sa description") && task(&b).s("description").contains(WORDS), "{said}");
    assert_eq!(relu(&id).s("reponse"), "corriger");
}

#[test]
fn what_is_refused_sends_nothing_adds_nothing_and_keeps_the_line() {
    let w = world();
    let (id, _) = as_agent(&w);
    note(&id, &[]);
    let (before, n, tasks) = (task(&id), told(&w, &id).len(), all());
    assert!(refused(&["choix", "corriger", &id, "1", WORDS]).contains("never by a task's agent"));
    in_pane(&w, "");
    for bad in [vec!["choix", "corriger"], vec!["choix", "corriger", &id], vec!["choix", "corriger", &id, "1"], vec!["choix", "corriger", &id, "1", "  "], vec!["choix", "corriger", &id, "x", "t"], vec!["choix", "corriger", &id, "2", "t"], vec!["choix", "corriger", "proj/99", "1", "t"]] { refused(&bad); }
    assert_eq!((task(&id), told(&w, &id).len(), all()), (before.clone(), n, tasks.clone()));
    // A new task cannot be started in a repo that is put away: nothing of it is left.
    patch(&id, |t| { t.put("stage", "done"); }).unwrap();
    ok(&["archive", "--repo", "proj"]);
    let why = refused(&["choix", "corriger", &id, "1", WORDS]);
    assert!(why.contains("archived") && relu(&id).is_null(), "{why}");
    ok(&["restore", "--repo", "proj"]);
    assert_eq!(all(), tasks);
    patch(&id, |t| { let mut c = t.arr("choix").to_vec(); c[0]["aConfirmer"] = json!(true); t.put("choix", c); }).unwrap();
    assert!(refused(&["choix", "corriger", &id, "1", WORDS]).contains("to confirm"));
    assert_eq!(all(), tasks);
}

#[test]
fn a_task_whose_agent_is_asleep_or_gone_is_started_again_with_the_correction() {
    let w = world();
    let (id, sha) = chose(&w);
    let pane = task(&id).at("link").t("pane");
    w.patch(|s| { for p in s["panes"].as_array_mut().unwrap() { if p.s("pane_id") == pane { p["agent"] = Value::Null; } } });
    w.script(json!({ "worker": [{ "status": "working" }] }));
    ok(&["choix", "corriger", &id, "1", WORDS]);
    let t = settle(&id);
    assert_eq!(t.s("stage"), "working");
    whole(&id, &sha, &told(&w, &id).pop().unwrap());
    assert_eq!(listed(), 0);
}

#[test]
fn an_answer_to_a_choice_reported_again_meanwhile_is_kept_with_the_one_it_was_given_to() {
    let w = world();
    let (id, sha) = chose(&w);
    let seen = noted(&id)[0].clone();
    let mut now = seen.clone();
    now["commit"] = json!("0123456789");
    sw::actions::reread::keep(&mut now, &seen, sw::json::obj(json!({ "reponse": "corriger", "texte": WORDS })), "");
    assert!(now.at("relu").is_null());
    assert_eq!((now.arr("relusAvant")[0].s("commit"), now.arr("relusAvant")[0].s("texte")), (sha.as_str(), WORDS));
}

#[test]
fn two_corrections_at_once_send_one_message() {
    let w = world();
    let (id, _) = chose(&w);
    let before = told(&w, &id).len();
    // Another session is answering: this one waits for it, finds its answer, and sends nothing.
    let (there, go) = (std::sync::mpsc::channel(), std::sync::mpsc::channel::<()>());
    let other = { let id = id.clone(); std::thread::spawn(move || sw::actions::reread::answered(&id, || {
        there.0.send(()).unwrap();
        go.1.recv().unwrap();
        patch(&id, |t| { let mut c = t.arr("choix").to_vec(); c[0]["relu"] = json!({ "reponse": "ok", "par": "x", "at": 1 }); t.put("choix", c); }).map(|_| ())
    }).map_err(|e| e.msg)) };
    there.1.recv().unwrap();
    go.0.send(()).unwrap();
    assert!(refused(&["choix", "corriger", &id, "1", WORDS]).contains("already"));
    other.join().unwrap().unwrap();
    assert_eq!(told(&w, &id).len(), before);
}

#[test]
fn any_text_is_words_whatever_it_looks_like() {
    for text in ["--force doit être retiré", "--json", "--help", "--"] {
        let w = world();
        let (id, _) = chose(&w);
        ok(&["choix", "corriger", &id, "1", text]);
        assert_eq!(relu(&id).s("texte"), text);
    }
    let w = world();
    let (id, _) = chose(&w);
    ok(&["choix", "corriger", &id, "1", "--", "--json"]);
    assert_eq!(relu(&id).s("texte"), "--json");
}

#[test]
fn a_task_that_ends_while_the_correction_waits_for_it_gets_a_new_task() {
    let w = world();
    let (id, _) = chose(&w);
    patch(&id, |t| { t.put("stage", "queued"); }).unwrap();
    let (there, go) = (std::sync::mpsc::channel(), std::sync::mpsc::channel::<()>());
    let ends = { let id = id.clone(); std::thread::spawn(move || sw::store::files::with_task_lock(&id, 0, || {
        there.0.send(()).unwrap();
        go.1.recv().unwrap();
        let mut t = sw::store::tasks::get(&id).unwrap();
        t.put("stage", "done");
        sw::store::tasks::save(&t)
    }).map_err(|e| e.msg)) };
    there.1.recv().unwrap();
    // It ends while the correction waits for its lock.
    go.0.send(()).unwrap();
    ok(&["choix", "corriger", &id, "1", WORDS]);
    ends.join().unwrap().unwrap();
    assert!(task(&id).s("stage") == "done" && queued(&id).is_empty());
    assert!(task(&relu(&id).t("tache")).s("description").contains(WORDS));
}

#[test]
fn a_task_of_another_session_of_this_machine_is_told_in_its_own() {
    let w = world();
    let (id, _) = chose(&w);
    let d = working(&w, "Elsewhere");
    after(&d, &id);
    patch(&d, |t| { t.obj_mut("link").put("socket", "/other.sock"); }).unwrap();
    ok(&["choix", "corriger", &id, "1", WORDS]);
    assert!(told(&w, &d).pop().unwrap().contains(WORDS));
}
