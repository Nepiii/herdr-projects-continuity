//! Reversible reports continue only for a diff that will go through review.
use super::{at_work, measures::journal, pane, reported, says};
use crate::common::{self, *};
use common::pilot::{in_pane, ok};
use serde_json::json;
use std::path::{Path, PathBuf};
use sw::json::*;

mod choice_review;
mod report_files;

const SUGGESTION: &str = "Keep the assertions for proj/134.";
const QUESTION: &str = "Keep the assertions?";

fn ask(id: &str, motif: Option<&str>, suggest: Option<&str>) -> String {
    let mut args = vec!["report", id, "--state", "blocked", "--question", QUESTION, "--pourquoi", "The assertions cover empty input."];
    if let Some(motif) = motif { args.extend(["--motif", motif]); }
    if let Some(suggest) = suggest { args.extend(["--suggest", suggest]); }
    ok(&args)
}

fn start(w: &World, diff: bool) -> (String, PathBuf) {
    let (id, conversation) = at_work(w, false, 1);
    let t = task(&id);
    if diff {
        let tree = Path::new(t.s("worktree"));
        std::fs::write(tree.join("assertions.txt"), "empty input\n").unwrap();
        git(tree, &["add", "assertions.txt"]);
        git(tree, &["commit", "-qm", "Cover empty input"]);
    }
    in_pane(w, t.at("link").s("pane"));
    (id, conversation)
}

fn final_report(id: &str, text: &str) {
    let dir = sw::research::report_folder(&task(id));
    std::fs::create_dir_all(&dir).unwrap();
    std::fs::write(dir.join("report.md"), format!("## Choix faits sans Jean\n{text}\n")).unwrap();
}

fn finish(w: &World, id: &str, conversation: &Path) -> Obj {
    ready(id);
    let at = sw::clock::now() + 1;
    says(conversation, at, "Done.");
    pane(w, id, "done", true);
    reported(id, conversation);
    settle(id)
}

#[test]
fn automatic_recommendation_continues_the_turn_measures_and_runs_the_reviewer() {
    let w = world();
    let (id, conversation) = start(&w, true);
    ready(&id);
    let msg = ask(&id, Some("choix-code-local"), Some(SUGGESTION));
    assert!(msg.contains("Applique ta recommandation") && msg.contains(SUGGESTION), "{msg}");
    let t = task(&id);
    assert_eq!(t.s("stage"), "working");
    assert!(!t.b("ready") && t.b("turnOpen"), "{t:?}");
    assert!(!sw::shown::states::needs_you(&row(&id)));
    let events = journal(&id);
    assert_eq!(events.len(), 1, "{events:?}");
    assert_eq!((events[0].s("event"), events[0].s("by"), events[0].s("motif")), ("answered", "auto-recommandation", "choix-code-local"));

    final_report(&id, "Kept the assertions because they reproduce the empty-input case.");
    let t = finish(&w, &id, &conversation);
    assert_eq!(t.s("stage"), "approval", "{}", t.at("failure"));
    assert!(!t.at("review").s("choiceFingerprint").is_empty());
    let briefs = w.state();
    let brief = briefs.arr("briefs").last().unwrap().as_str().unwrap();
    assert!(brief.contains(SUGGESTION) && brief.contains("reproduce the empty-input case"), "{brief}");
}

#[test]
fn automatic_recommendation_requires_its_allowlisted_motif_suggestion_diff_and_review() {
    for (motif, suggest, diff, review) in [
        (Some("regle-metier"), Some(SUGGESTION), true, "repos"),
        (None, Some(SUGGESTION), true, "repos"),
        (Some("test-local"), None, true, "repos"),
        (Some("test-local"), Some(SUGGESTION), false, "repos"),
        (Some("test-local"), Some(SUGGESTION), true, "never"),
    ] {
        let w = world_with(Opts { repo: true, settings: json!({ "review.when": review }), ..Default::default() });
        let (id, _) = start(&w, diff);
        let msg = ask(&id, motif, suggest);
        assert!(!msg.contains("Applique ta recommandation"), "{motif:?}: {msg}");
        assert_eq!(task(&id).s("stage"), "asks");
        assert!(sw::shown::states::needs_you(&row(&id)));
        assert!(journal(&id).iter().all(|e| e.s("event") == "asked"));
    }
}

#[test]
fn automatic_recommendation_does_not_finish_if_the_diff_disappears() {
    let w = world();
    let (id, conversation) = start(&w, true);
    ask(&id, Some("test-local"), Some(SUGGESTION));
    let t = task(&id);
    git(Path::new(t.s("worktree")), &["revert", "--no-edit", "HEAD"]);
    final_report(&id, "Ran the empty input test.");
    let t = finish(&w, &id, &conversation);
    assert_eq!(t.s("stage"), "failed", "{}", t.at("failure"));
    assert_eq!(t.at("failure").s("stage"), "review");
    assert!(w.state().arr("briefs").is_empty());
}

#[test]
fn automatic_recommendation_only_answers_new_reports_and_stale_stops_cannot_restore_a_wait() {
    let w = world();
    let (id, _) = start(&w, true);
    ask(&id, Some("regle-metier"), Some(SUGGESTION));
    let was = task(&id);
    ask(&id, Some("test-local"), Some(SUGGESTION));
    assert_eq!(task(&id).s("stage"), "asks", "an already open wait still waits");
    ready(&id);
    ask(&id, Some("test-local"), Some(SUGGESTION));
    let current = task(&id);
    assert_eq!(current.s("stage"), "working");
    sw::finish::waiting::stay(&id, &was, None, obj(json!({"comp": 7})), "");
    assert_eq!(task(&id), current);
}

#[test]
fn automatic_recommendation_review_is_not_reused_after_the_report_changes_at_the_same_commit() {
    let w = world();
    let (id, conversation) = start(&w, true);
    ask(&id, Some("test-local"), Some(SUGGESTION));
    final_report(&id, "Ran the empty input test.");
    let before = finish(&w, &id, &conversation);
    assert_eq!(before.s("stage"), "approval", "{}", before.at("failure"));
    let head = before.t("reviewedHead");
    let first = before.at("review").t("choiceFingerprint");

    w.script(json!({ "worker": [{ "status": "working" }] }));
    sw::actions::talk::reply(&id, "Confirm which input was used.", "you").unwrap();
    settle(&id);
    sw::clock::set(Some(sw::clock::now()));
    final_report(&id, "Ran the test with missing and empty input.");
    finish(&w, &id, &conversation);
    sw::clock::advance(70_000);
    sw::housekeeping::housekeeping(&w.socket, sw::housekeeping::Force::Yes);
    let after = settle(&id);
    assert_eq!(after.s("stage"), "approval", "{}", after.at("failure"));
    assert_eq!(after.s("reviewedHead"), head);
    assert_eq!(after.i("reviewRound"), 2);
    assert_ne!(after.at("review").s("choiceFingerprint"), first);
    assert!(w.state().arr("briefs").last().unwrap().as_str().unwrap().contains("missing and empty input"));
    assert!(std::fs::read_to_string(before.at("report").s("link")).unwrap().contains("Ran the empty input test."));
    assert!(std::fs::read_to_string(after.at("report").s("link")).unwrap().contains("Ran the test with missing and empty input."));
}

#[test]
fn automatic_recommendation_journal_keeps_the_adopted_execution_when_its_letter_is_reused() {
    let w = world();
    w.script(json!({ "worker": [step(1), step(2)] }));
    let id = w.add("Try both changes");
    delegate_with(&id, json!({ "attempts.by": 2, "attempts.pick": "you" }));
    assert_eq!(settle_all(&id).s("stage"), "pick");
    let first = kid(&id, "A");
    sw::attempts::settle::pick(&id, "A").unwrap();
    assert_eq!(settle_all(&id).s("stage"), "approval");

    w.script(json!({ "worker": [{ "status": "working" }] }));
    sw::actions::talk::reply(&id, "Run one more isolated test.", "you").unwrap();
    let t = settle(&id);
    in_pane(&w, t.at("link").s("pane"));

    let file = sw::store::measures::file();
    let backup = w.base.join("old-measures.jsonl");
    std::fs::rename(&file, &backup).unwrap();
    std::fs::create_dir(&file).unwrap();
    assert!(ask(&id, Some("test-local"), Some(SUGGESTION)).contains(SUGGESTION));

    let replacement = sw::store::attempts::create_attempt(&task(&id), "A", "claude", Obj::new()).unwrap();
    assert_eq!(replacement.s("id"), first.s("id"));
    assert_ne!(replacement.at("attemptExecution"), first.at("attemptExecution"));

    std::fs::remove_dir(&file).unwrap();
    std::fs::rename(&backup, &file).unwrap();
    sw::store::measures::journal::retry();
    sw::store::measures::journal::retry();
    let measured: Vec<_> = journal(&id).into_iter().filter(|e| e.s("by") == "auto-recommandation").collect();
    assert_eq!(measured.len(), 1);
    assert!(measured[0].at("attempt_id").as_u64().is_some());
    assert_eq!(measured[0].at("attempt_id"), first.at("attemptExecution"));
}
