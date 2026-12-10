//! A blocked report requires a named motif for every caller, and older valid motifs keep their marks.
use super::{at_work, pane, reported, says};
use crate::common;
use common::pilot::{cli, in_pane, ok, refused};
use common::*;
use serde_json::json;
use sw::json::*;

const EX4: &str = "Réécrire l'exemple EX4 ? Recommandation : oui";
const MIGRATION: &str = "Migration de base : accord de Jean requis";
const ACCEPTED: [(&str, &str, &str); 7] = [
    ("regle-metier", "question", "?"), ("acces", "auth", "@"), ("message-tiers", "question", "?"),
    ("outil-en-panne", "question", "?"), ("client", "question", "?"), ("irreversible", "permission", "!"),
    ("meta-analyse", "permission", "!"),
];
fn require() { in_pane_none(); ok(&["set", "report.motifs", "required"]); }
fn in_pane_none() { unsafe { std::env::remove_var("HERDR_PANE_ID"); } }
/// A task whose agent is at work, and the commands that follow run in its pane.
fn as_agent(w: &World) -> (String, std::path::PathBuf) {
    let (id, file) = at_work(w, false, 1);
    in_pane(w, &task(&id).at("link").t("pane"));
    (id, file)
}
/// Refused, and nothing of the task changed.
fn refused_untouched(id: &str, args: &[&str]) -> String {
    let before = task(id);
    let why = refused(args);
    assert_eq!(task(id), before, "{args:?}");
    why
}

#[test]
fn required_refuses_the_agents_question_of_tck_2101_and_gives_the_choice_to_make() {
    let w = world();
    require();
    let (id, _) = as_agent(&w);
    let why = refused_untouched(&id, &["report", &id, "--state", "blocked", "--kind", "question", "--msg", EX4, "--suggest", "oui"]);
    assert!(why.contains("take the option you recommend and carry on"), "{why}");
    for m in ["regle-metier", "acces", "message-tiers", "outil-en-panne", "attente-resultat"] { assert!(why.contains(m), "{m}: {why}"); }
    assert_eq!(task(&id).s("stage"), "working");
    // Waiting for someone else has no way round it either.
    refused_untouched(&id, &["report", &id, "--state", "blocked", "--kind", "other", "--msg", "Waits for Alex"]);
    in_pane(&w, "");
}

#[test]
fn required_takes_the_migration_wait_as_irreversible_and_refuses_the_older_permission() {
    let w = world();
    require();
    let (id, file) = as_agent(&w);
    refused_untouched(&id, &["report", &id, "--state", "blocked", "--kind", "permission", "--msg", MIGRATION]);
    ok(&["report", &id, "--state", "blocked", "--motif", "irreversible", "--msg", MIGRATION, "--question", "May I continue?", "--suggest", "Yes, continue.", "--pourquoi", "The work is ready for a decision."]);
    // Its turn ends: it waits for you, nothing is checked or merged.
    says(&file, task(&id).at("blocked").i("at") + 1, "I wait.");
    pane(&w, &id, "done", true); reported(&id, &file);
    let t = settle(&id);
    assert_eq!((t.s("stage"), t.s("kind"), t.s("msg"), t.at("blocked").s("motif")), ("asks", "permission", MIGRATION, "irreversible"));
    assert!(sw::shown::states::needs_you(&row(&id)));
    in_pane(&w, "");
}

#[test]
fn every_motif_has_its_mark_and_a_word_off_the_list_is_refused_whoever_gives_it() {
    for mode in ["optional", "required"] {
        let w = world();
        in_pane_none();
        ok(&["set", "report.motifs", mode]);
        let (id, _) = as_agent(&w);
        for (m, kind, mark) in ACCEPTED {
            ok(&["report", &id, "--state", "blocked", "--motif", m, "--msg", "why", "--question", "May I continue?", "--suggest", "Yes, continue.", "--pourquoi", "The work is ready for a decision."]);
            let r = row(&id);
            assert_eq!((r.s("kind"), sw::board::theme::marks::mark("blocked", r.s("kind"), true), sw::shown::states::needs_you(&r)), (kind, mark, true), "{m}");
            let text = common::board::open(&w.root, 30).text();
            assert!(text.lines().any(|l| l.contains("Interview the human") && l.contains(mark)), "{m}: {text}");
        }
        for off in [vec![], vec!["--motif", "question"], vec!["--motif", "Client"], vec!["--motif", "accès"], vec!["--motif="], vec!["--motif"]] {
            let args = [vec!["report", &id, "--state", "blocked", "--msg", "why"], off].concat();
            for who in [task(&id).at("link").t("pane"), String::new()] { in_pane(&w, &who); refused_untouched(&id, &args); }
        }
        in_pane(&w, "");
    }
}

#[test]
fn your_own_report_the_reviewers_and_chat_tasks_also_require_a_motif() {
    let w = world();
    require();
    let (id, _) = at_work(&w, false, 1);
    in_pane(&w, "");
    refused_untouched(&id, &["report", &id, "--state", "blocked", "--kind", "question", "--msg", EX4]);
    let by = |own: &'static str| sw::actions::filing::report(&id, sw::actions::filing::Report { state: "blocked".into(), kind: "other".into(), msg: "why".into(), own, ..Default::default() });
    assert!(by("reviewer").is_err());
    assert!(by("agent").is_err());
    // A chat-only task can still wait on a third party with an explicit motif.
    w.script(json!({ "worker": [{ "status": "working" }] }));
    let chat = sw::actions::filing::add(&w.root, "Talk it over", sw::actions::filing::AddOpts { settings: vec![("chat.only".into(), json!(true))], ..Default::default() }).unwrap().t("id");
    delegate(&chat);
    settle(&chat);
    in_pane(&w, &task(&chat).at("link").t("pane"));
    assert_eq!(sw::cli::caller().map(|c| (c.0.t("id"), c.1)), Some((chat.clone(), "agent")));
    refused_untouched(&chat, &["report", &chat, "--state", "blocked", "--kind", "other", "--msg", "Waits for Alex"]);
    ok(&["report", &chat, "--state", "blocked", "--motif", "message-tiers", "--kind", "other", "--msg", "Waits for Alex", "--question", "May I continue?", "--suggest", "Yes, continue.", "--pourquoi", "The work is ready for a decision."]);
    assert_eq!(task(&chat).s("kind"), "other");
    in_pane(&w, "");
}

#[test]
fn the_setting_is_optional_until_you_say_required_and_takes_no_other_word() {
    let _w = world();
    in_pane_none();
    assert_eq!(sw::store::settings::lookup::setting("report.motifs", None), json!("optional"));
    assert!(cli(&["set", "report.motifs", "always"]).is_err());
    ok(&["set", "report.motifs", "required"]);
    assert_eq!(sw::store::settings::lookup::setting("report.motifs", None), json!("required"));
}
