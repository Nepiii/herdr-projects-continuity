//! A choice an agent notes on its task (`report --choix`): taken without stopping it, numbered, shown on the task, held
//! to a commit of its own at `ready`, undone by `git revert`, and no wait for the tasks that do not depend on it.
use super::at_work;
use crate::common;
use common::pilot::{in_pane, ok, refused};
use common::*;
use serde_json::{json, Value};
use std::path::{Path, PathBuf};
use sw::json::*;

const EX4: &str = "Réécrire l'exemple EX4 ?";
/// What `ready` asks of a choice's commit.
mod ready;
/// Your correction of one.
mod correct;
/// The forms of its line, and one reported again.
mod forms;
/// One that tasks of another machine are after.
mod far;
/// One that `tell` refuses.
mod refused;
/// The list of those nobody reread.
mod reread;

/// A task whose agent is at work, in whose pane the commands that follow run, and its worktree.
fn as_agent(w: &World) -> (String, PathBuf) {
    let (id, _) = at_work(w, false, 1);
    in_pane(w, &task(&id).at("link").t("pane"));
    let tree = PathBuf::from(task(&id).s("worktree"));
    (id, tree)
}
fn args<'a>(id: &'a str, more: &[&'a str]) -> Vec<&'a str> { [&["report", id, "--choix", "--question", EX4, "--option", "oui", "--pourquoi", "EX4 contredit la règle 3", "--preuve", "npm test : 12 passed"], more].concat() }
fn note(id: &str, more: &[&str]) -> String { ok(&args(id, more)) }
/// Another choice than EX4's: its own question.
fn note_q(id: &str, q: &str) -> String { ok(&["report", id, "--choix", "--question", q, "--option", "oui", "--pourquoi", "p", "--preuve", "e"]) }
fn commit(tree: &Path, file: &str, message: &str) -> String {
    std::fs::write(tree.join(file), format!("{message}\n")).unwrap();
    git(tree, &["add", "-A"]); git(tree, &["commit", "-qm", message]);
    git(tree, &["rev-parse", "HEAD"])
}
fn noted(id: &str) -> Vec<Value> { task(id).arr("choix").to_vec() }
fn ready_refused(id: &str) -> String {
    let before = task(id);
    let why = refused(&["report", id, "--state", "ready", "--msg", "Done."]);
    assert_eq!(task(id), before, "a refused ready changes nothing");
    why
}
fn ready_passes(id: &str) { ok(&["report", id, "--state", "ready", "--msg", "Done."]); assert!(sw::flow::ready::pending(&task(id))); }

#[test]
fn the_question_of_tck_2101_is_taken_as_a_choice_the_agent_goes_on_and_the_task_shows_it() {
    for mode in ["optional", "required"] {
        let w = world();
        in_pane(&w, "");
        ok(&["set", "report.motifs", mode]);
        let (id, tree) = as_agent(&w);
        let before = task(&id);
        let sha = commit(&tree, "ex4.md", &format!("Réécrire EX4\n\nChoix: {id}#1"));
        let said = note(&id, &["--commit", &sha[..8]]);
        assert!(said.contains("Carry on") && said.contains(&format!("Choix: {id}#1")), "{said}");
        let t = task(&id);
        for k in ["stage", "msg", "kind", "turnOpen", "reportSeq", "ready", "blocked", "selfBlocked", "armedAt"] { assert_eq!(t.at(k), before.at(k), "{k}"); }
        assert_eq!(t.s("stage"), "working");
        assert!(!sw::shown::states::needs_you(&row(&id)));
        let c = &noted(&id)[0];
        assert_eq!((c.i("n"), c.s("question"), c.s("option"), c.s("pourquoi"), c.s("preuve"), c.s("commit")), (1, EX4, "oui", "EX4 contredit la règle 3", "npm test : 12 passed", sha.as_str()));
        assert_eq!(c.get("aConfirmer"), Some(&Value::Null), "there, and empty");
        in_pane(&w, "");
        // On the task's panel: its five fields, and the one to confirm.
        let mut b = common::board::open(&w.root, 60);
        let r = b.s.current().unwrap().clone();
        let panel = |b: &mut common::board::Board, full| sw::board::view::panel::panel(&mut b.s, &b.theme, &r, 90, full, 0).iter().map(|l| l.text()).collect::<Vec<_>>().join("\n");
        let whole = panel(&mut b, true);
        for x in ["Choice 1", EX4, "oui", "EX4 contredit la règle 3", "npm test : 12 passed", &sha[..7], "To confirm"] { assert!(whole.contains(x), "{x}: {whole}"); }
        let beside = panel(&mut b, false);
        assert!(beside.contains("Choice 1") && beside.contains(EX4) && beside.contains("shows the whole task"), "{beside}");
    }
}

#[test]
fn a_choice_without_a_commit_is_marked_so_and_holds_up_no_ready() {
    let w = world();
    let (id, _) = as_agent(&w);
    note(&id, &[]);
    note_q(&id, "Another?");
    assert_eq!(noted(&id).iter().map(|c| (c.i("n"), c.at("commit").clone())).collect::<Vec<_>>(), vec![(1, Value::Null), (2, Value::Null)]);
    let mut b = common::board::open(&w.root, 60);
    let r = b.s.current().unwrap().clone();
    let whole = sw::board::view::panel::panel(&mut b.s, &b.theme, &r, 90, true, 0).iter().map(|l| l.text()).collect::<Vec<_>>().join("\n");
    assert_eq!(whole.matches("sans commit").count(), 2, "{whole}");
    ready_passes(&id);
    in_pane(&w, "");
}

#[test]
fn on_a_low_board_the_panel_still_says_how_many_choices_there_are() {
    let w = world();
    let (id, _) = as_agent(&w);
    for i in 0..8 { note_q(&id, &format!("Question {i}?")); }
    in_pane(&w, "");
    sw::store::tasks::patch(&id, |t| { t.put("description", "A long description. ".repeat(40)); }).unwrap();
    let mut b = common::board::open(&w.root, 60);
    let r = b.s.current().unwrap().clone();
    for fit in [12, 16, 24, 40] {
        let text = sw::board::view::panel::panel(&mut b.s, &b.theme, &r, 60, false, fit).iter().map(|l| l.text()).collect::<Vec<_>>().join("\n");
        assert!(text.contains("Choices · 8"), "{fit}: {text}");
    }
}

#[test]
fn what_is_missing_unknown_or_not_the_agents_is_refused_and_nothing_is_noted() {
    let w = world();
    let (id, _) = as_agent(&w);
    let no = |a: &[&str]| { let before = task(&id); let why = refused(a); assert_eq!(task(&id), before, "{a:?}"); why };
    for k in ["--question", "--option", "--pourquoi", "--preuve"] {
        let full = args(&id, &[]);
        let at = full.iter().position(|x| *x == k).unwrap();
        let without = [&full[..at], &full[at + 2..]].concat();
        assert!(no(&without).contains(k), "{k}");
        for empty in [vec![k, " "], vec![k]] { assert!(no(&[without.clone(), empty].concat()).contains(k), "{k}"); }
    }
    for bad in [vec!["--commit"], vec!["--commit="], vec!["--commit", "deadbeef"], vec!["--commit", "-1"], vec!["--state", "blocked"], vec!["--state", "ready"], vec!["--motif", "client"], vec!["--msg", "x"]] { no(&args(&id, &bad)); }
    // Its words without --choix are no report of anything.
    no(&["report", &id, "--state", "blocked", "--motif", "client", "--msg", "x", "--question", EX4]);
    in_pane(&w, "");
    no(&args(&id, &[])); // you
    let other = w.add("Another task");
    delegate(&other); settle(&other);
    in_pane(&w, &task(&other).at("link").t("pane"));
    no(&args(&id, &[])); // another task's agent
    in_pane(&w, "");
}

#[test]
fn the_refusal_of_a_wait_gives_the_exact_form_of_a_choice() {
    let w = world();
    in_pane(&w, "");
    ok(&["set", "report.motifs", "required"]);
    let (id, _) = as_agent(&w);
    let why = refused(&["report", &id, "--state", "blocked", "--kind", "question", "--msg", EX4]);
    assert!(why.contains(&format!("report {id} --choix --question \"<question>\" --option \"<the option you take>\" --pourquoi \"<why>\" --preuve \"<proof>\" [--commit <sha>]")), "{why}");
    assert!(why.contains(&format!("Choix: {id}#1")), "{why}");
    note(&id, &[]);
    assert!(refused(&["report", &id, "--state", "blocked", "--msg", EX4]).contains(&format!("Choix: {id}#2")), "the number its next choice gets");
    in_pane(&w, "");
}

#[test]
fn a_task_after_one_with_a_choice_to_confirm_waits_for_its_merge_and_one_without_a_link_starts() {
    let w = world_with(Opts { repo: true, settings: json!({ "review.when": "never" }), ..Default::default() });
    w.script(json!({ "worker": [step(1), step(2), step(3)] }));
    let first = to_approval(&w, "Change the skill");
    sw::store::tasks::patch(&first, |t| { t.put("choix", json!([{ "n": 1, "question": EX4, "aConfirmer": true }])); }).unwrap();
    in_pane(&w, "");
    ok(&["add", "Take it in", "--repo", &w.root_str(), "--after", &first, "--delegate"]);
    ok(&["add", "On its own", "--repo", &w.root_str(), "--delegate"]);
    sw::housekeeping::housekeeping(&w.socket, sw::housekeeping::Force::Yes);
    assert_eq!(settle("proj/2").s("stage"), "after");
    assert_eq!(settle("proj/3").s("stage"), "approval");
    sw::actions::finish_line::approve(&first, None, false).unwrap();
    assert_eq!(settle(&first).s("stage"), "done");
    sw::housekeeping::housekeeping(&w.socket, sw::housekeeping::Force::Yes);
    assert!(!["after", "queued"].contains(&settle("proj/2").s("stage")));
}

#[test]
fn a_new_round_keeps_the_choices_of_the_last_and_asks_for_no_commit_of_theirs() {
    let w = world();
    let (id, tree) = as_agent(&w);
    let sha = commit(&tree, "a.md", &format!("One\n\nChoix: {id}#1"));
    note(&id, &["--commit", &sha]);
    in_pane(&w, "");
    // Done and cleaned up: the next round starts on a fresh branch, where that commit (squashed into main) is not.
    sw::store::tasks::patch(&id, |t| { t.put("stage", "done"); t.put("cleaned", true); }).unwrap();
    w.script(json!({ "worker": [{ "status": "working" }] }));
    delegate(&id);
    let t = settle(&id);
    assert_eq!(t.s("stage"), "working", "{}", t.at("failure"));
    assert_ne!(t.s("worktree"), tree.display().to_string());
    in_pane(&w, &t.at("link").t("pane"));
    commit(Path::new(t.s("worktree")), "b.md", &format!("Two\n\nChoix: {id}#2"));
    note(&id, &["--commit", "HEAD"]);
    assert_eq!(noted(&id).iter().map(|c| c.i("n")).collect::<Vec<_>>(), vec![1, 2]);
    ready_passes(&id);
    in_pane(&w, "");
}

#[test]
fn the_chosen_attempts_choices_are_the_tasks_and_still_answer_to_their_commits() {
    let w = world_with(Opts { repo: true, settings: json!({ "review.when": "never" }), ..Default::default() });
    w.script(json!({ "worker": [step(1), step(2)] }));
    let id = w.add("Greet");
    delegate_with(&id, json!({ "attempts.by": 2 }));
    settle_all(&id);
    assert_eq!(task(&id).s("stage"), "pick");
    let a = kid(&id, "A").t("id");
    in_pane(&w, &task(&a).at("link").t("pane"));
    let tree = PathBuf::from(task(&a).s("worktree"));
    let sha = commit(&tree, "a.md", &format!("One\n\nChoix: {a}#1"));
    sw::store::tasks::patch(&a, |t| { t.put("stage", "working"); }).unwrap();
    note(&a, &["--commit", &sha]);
    sw::store::tasks::patch(&a, |t| { t.put("stage", "tried"); }).unwrap();
    in_pane(&w, "");
    sw::store::tasks::patch(&id, |t| { t.put("choix", json!([{ "n": 1, "question": "an earlier round's", "commit": null }])); }).unwrap();
    sw::attempts::settle::pick(&id, "A").unwrap();
    assert_eq!(noted(&id).iter().map(|c| (c.i("n"), c.t("commit"))).collect::<Vec<_>>(), vec![(1, String::new()), (2, sha)]);
    in_pane(&w, &task(&id).at("link").t("pane"));
    ok(&["report", &id, "--state", "ready", "--msg", "Done."]);
    git(&tree, &["reset", "-q", "--hard", "HEAD~1"]);
    refused(&["report", &id, "--state", "ready", "--msg", "Done."]);
    in_pane(&w, "");
}
