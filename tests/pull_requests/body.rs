//! The description of a pull request the board opens (finish/pr_body.rs): the agent's closing note with its lines, else
//! its report's message with its own; `Demande :` and `Corrige :` lines alone on theirs, never made up, and kept when a
//! long note is cut; never written again once the pull request is open.
use crate::common;
use common::*;
use serde_json::{json, Value};
use sw::flow::git::gh;
use sw::json::*;

pub const NOTE: &str = "La facture se relit maintenant.\n\n## Ce qui change\n\n- le total est juste\n- l'export garde ses lignes\n  - même vides\n\nDemande : 2026-12-27 09:15, message WhatsApp d'Arthur\nCorrige : #324, cause D\n\n```\nnpm run check\n```";
const ASKED: &str = "Demande : 2026-12-27 09:15, message WhatsApp d'Arthur";
const FIXES: &str = "Corrige : #324, cause D";

pub fn pr_world(steps: Value) -> World {
    let w = world_with(Opts { repo: true, origin: true, settings: json!({ "review.when": "never" }), ..Default::default() });
    w.script(json!({ "worker": steps }));
    w
}
pub fn work(n: i64, more: Value) -> Value { let mut s = step(n); for (k, v) in more.as_object().cloned().unwrap_or_default() { s[k] = v; } s }
/// The body GitHub has now: what `pr create` or `pr edit` was given last.
pub fn body(w: &World) -> String { serde_json::from_str::<Value>(&gh(&["pr", "view", "7", "--json", "body"], &w.root, 1000).stdout).unwrap().t("body") }
fn edits(w: &World) -> usize { gh_log(w).matches("pr edit").count() }

#[test]
fn the_closing_note_is_the_description_line_for_line_whatever_the_report_s_message_says() {
    let w = pr_world(json!([work(1, json!({ "note": NOTE, "readyMsg": "Facture relue. Demande : 2026-12-27 09:15, message" }))]));
    let id = to_approval(&w, "Relire la facture");
    assert_eq!(body(&w), format!("{NOTE}\n\nTask: PRJ-1 (proj/1)"));
    assert!(gh_log(&w).contains("--title Relire la facture --body La facture se relit"), "{}", gh_log(&w));
    assert_eq!(task(&id).s("summary"), "Facture relue. Demande : 2026-12-27 09:15, message", "the task's own summary stays the report's");
}

#[test]
fn with_no_note_the_report_s_message_keeps_its_lines_and_no_line_is_made_up() {
    let w = pr_world(json!([work(1, json!({ "note": null, "ready": true, "readyMsg": "Fait.\r\n\r\n- un\r\n- deux" }))]));
    let id = to_approval(&w, "Sans note");
    assert_eq!(body(&w), "Fait.\n\n- un\n- deux\n\nTask: PRJ-1 (proj/1)");
    assert_eq!(task(&id).s("summary"), "Fait. - un - deux", "one line on the board, as before");
}

#[test]
fn an_earlier_question_is_never_the_description_and_neither_is_its_note() {
    let w = pr_world(json!([{ "note": "Demande : 2026-12-27 09:15, à confirmer\nBleu ou vert ?" }, work(1, json!({ "note": null, "ready": true, "readyMsg": "Vert." }))]));
    let id = w.add("Couleur");
    delegate(&id);
    settle(&id);
    sw::clock::advance(5000);
    sw::actions::talk::tell(&id, "Vert.", false).unwrap();
    assert_eq!(settle(&id).s("stage"), "approval", "{}", task(&id).at("failure"));
    assert_eq!(body(&w), "Vert.\n\nTask: PRJ-1 (proj/1)");
}

#[test]
fn a_note_kept_from_a_round_that_opened_no_pull_request_is_the_description_of_the_one_the_next_round_opens() {
    let w = pr_world(json!([work(1, json!({ "note": NOTE })), work(2, json!({ "note": null, "ready": true, "readyMsg": "Réessayé." }))]));
    w.gh_says(json!({ "createFail": "HTTP 502" }));
    let id = w.add("Deux tours");
    delegate(&id);
    assert_eq!(settle(&id).at("failure").s("title"), "Could not open the pull request");
    w.gh_says(json!({}));
    sw::clock::advance(5000);
    sw::actions::talk::tell(&id, "Réessaie.", false).unwrap();
    assert_eq!(settle(&id).s("stage"), "approval", "{}", task(&id).at("failure"));
    assert_eq!(body(&w), format!("{NOTE}\n\nTask: PRJ-1 (proj/1)"));
}

#[test]
fn finished_by_hand_with_no_report_the_note_of_that_turn_is_the_description() {
    let w = pr_world(json!([work(1, json!({ "note": NOTE, "ready": false }))]));
    let id = w.add("Sans rapport");
    delegate(&id);
    assert_eq!(settle(&id).s("stage"), "working");
    sw::actions::finish_line::finish_anyway(&id).unwrap();
    assert_eq!(settle(&id).s("stage"), "approval", "{}", task(&id).at("failure"));
    assert_eq!(body(&w), format!("{NOTE}\n\nTask: PRJ-1 (proj/1)"));
}

#[test]
fn the_attempt_picked_of_several_brings_its_own_note() {
    let w = pr_world(json!([work(1, json!({ "note": "L'autre essai.", "readyMsg": "Un." })), work(2, json!({ "note": NOTE, "readyMsg": "Deux." }))]));
    let id = w.add("Deux essais");
    delegate_with(&id, json!({ "attempts.by": 2 }));
    settle_all(&id);
    sw::attempts::settle::pick(&id, "B").unwrap();
    assert_eq!(settle_all(&id).s("stage"), "approval", "{}", task(&id).at("failure"));
    assert_eq!(body(&w), format!("{NOTE}\n\nTask: PRJ-1 (proj/1)"));
}

#[test]
fn a_description_changed_by_hand_is_left_alone_by_a_later_round_and_so_is_one_opened_before_the_note_was_complete() {
    let w = pr_world(json!([work(1, json!({ "note": "Première version." })), work(2, json!({ "note": NOTE }))]));
    let id = to_approval(&w, "Reprise");
    let mine = format!("Écrit à la main.\n\n{ASKED}\n");
    gh(&["pr", "edit", "7", "--body", &mine], &w.root, 1000);
    sw::clock::advance(5000);
    sw::actions::talk::tell(&id, "Encore un point.", false).unwrap();
    let t = settle(&id);
    assert_eq!((t.s("stage"), t.s("summary")), ("approval", NOTE), "{}", t.at("failure"));
    assert_eq!((body(&w), edits(&w)), (mine.clone(), 1), "only the edit made by hand");
    sw::actions::finish_line::approve(&id, None, false).unwrap();
    assert_eq!(settle(&id).s("stage"), "done");
    assert_eq!((body(&w), edits(&w)), (mine, 1));
}

#[test]
fn a_note_longer_than_github_takes_is_cut_with_its_lines_its_task_and_its_issues_kept() {
    let long = "- un détail de plus, écrit en entier\n".repeat(3000);
    let w = pr_world(json!([work(1, json!({ "note": format!("Début.\n\n{long}\n{ASKED}\n{FIXES}\n\n{long}") }))]));
    let id = sw::actions::filing::add(&w.root, "Longue note", sw::actions::filing::AddOpts { settings: vec![("merge.closes".into(), json!("12, 13"))], ..Default::default() }).unwrap().t("id");
    delegate(&id);
    assert_eq!(settle(&id).s("stage"), "approval", "{}", task(&id).at("failure"));
    let b = body(&w);
    assert!(b.len() <= 65536 && b.len() > 60000, "{}", b.len());
    assert!(b.starts_with("Début.\n\n- un détail") && b.contains("cut here"), "{}", &b[b.len() - 600..]);
    for l in [ASKED, FIXES] { assert_eq!(b.lines().filter(|x| *x == l).count(), 1, "{l}"); }
    assert!(b.ends_with("\n\nTask: PRJ-1 (proj/1)\n\nCloses #12\nCloses #13"), "{}", &b[b.len() - 200..]);
}

#[test]
fn the_squash_commit_of_a_merge_never_takes_the_note() {
    let w = world_with(Opts { repo: true, settings: json!({ "review.when": "never" }), ..Default::default() });
    w.script(json!({ "worker": [work(1, json!({ "note": NOTE }))] }));
    let id = to_approval(&w, "Fusion locale");
    sw::actions::finish_line::approve(&id, None, false).unwrap();
    assert_eq!(settle(&id).s("stage"), "done", "{}", task(&id).at("failure"));
    assert_eq!(git(&w.root, &["log", "-1", "--format=%B"]).trim(), "Fusion locale\n\nTask: PRJ-1 (proj/1)");
}

#[test]
fn a_merge_through_the_pull_request_gives_gh_no_message_so_github_writes_it_as_the_repo_says() {
    let w = pr_world(json!([work(1, json!({ "note": NOTE }))]));
    let id = to_approval(&w, "Par la PR");
    sw::actions::finish_line::approve(&id, None, false).unwrap();
    assert_eq!(settle(&id).s("stage"), "done");
    let log = gh_log(&w);
    let merge = log.lines().find(|l| l.starts_with("pr merge") || l.contains("/merge")).unwrap();
    assert!(!merge.contains("--body") && !merge.contains("--subject") && !merge.contains("commit_message"), "{merge}");
}
