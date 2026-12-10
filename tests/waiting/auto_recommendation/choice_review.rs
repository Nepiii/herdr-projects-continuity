//! Published choices, fresh verdicts at merge time and review status across machines.
use super::*;
use proptest::prelude::ProptestConfig;
use proptest::test_runner::{RngAlgorithm, TestRng, TestRunner};

const DIRECT_MERGE: &str = "repos/{owner}/{repo}/pulls/7/merge";

#[test]
fn prj106_report_changes_while_the_direct_merge_request_is_in_flight() {
    choice_cases(2).run(&"[a-zA-Z0-9 ]{0,48}", |change| {
        for file in ["report.md", "report.html"] {
            let w = world_with(Opts { repo: true, origin: true, settings: json!({ "merge.checks": "none" }), ..Default::default() });
            let (id, conversation) = start(&w, true);
            ask(&id, Some("test-local"), Some(SUGGESTION));
            let folder = sw::research::report_folder(&task(&id));
            std::fs::create_dir_all(&folder).unwrap();
            let draft = folder.join(file);
            std::fs::write(&draft, "Kept the test for empty input.").unwrap();
            let first = finish(&w, &id, &conversation);
            assert_eq!(first.s("stage"), "approval");
            let measurement = || journal(&id).into_iter().filter(|e| e.s("by") == "auto-recommandation").collect::<Vec<_>>();
            let measured = measurement();
            assert_eq!(measured.len(), 1);
            let fake = w.gh.clone();
            let changed = format!("Removed the test for empty input. {change}");
            let edited = std::rc::Rc::new(std::cell::Cell::new(false));
            let edited_in_request = edited.clone();
            sw::flow::git::set_fake_gh(Some(std::rc::Rc::new(move |args| {
                if args[0] == "api" && args[1] == DIRECT_MERGE && !edited_in_request.replace(true) {
                    assert!(!fake.merged.get());
                    std::fs::write(&draft, &changed).unwrap();
                }
                fake.run(args)
            })));
            sw::actions::finish_line::approve(&id, None, false).unwrap();
            let after = settle(&id);
            assert!(edited.get() && w.gh.merged.get());
            assert_eq!(after.s("stage"), "done");
            assert_eq!(after.i("reviewRound"), first.i("reviewRound"));
            let served = std::fs::read_to_string(after.at("report").s("link")).unwrap();
            assert_eq!(served, "Kept the test for empty input.", "merging must keep publishing the report that was reviewed");
            assert!(sw::store::reviews::recommendations::covers(&after, after.at("review")));
            let route = format!("/{id}/reviewed-choices/{}/{file}", after.at("review").s("choiceFingerprint"));
            assert_eq!(sw::review_page::artifact_file(&route).unwrap(), Path::new(after.at("report").s("link")));
            assert_eq!(measurement(), measured);
        }
        Ok(())
    }).unwrap();
}

fn choice_cases(cases: u32) -> TestRunner {
    let config = ProptestConfig { cases, failure_persistence: None, max_shrink_iters: 0, ..ProptestConfig::default() };
    TestRunner::new_with_rng(config, TestRng::from_seed(RngAlgorithm::ChaCha, &[106; 32]))
}

fn merge_after_report_change(command: &'static str, file: &'static str, change: Option<String>) {
    let w = world_with(Opts { repo: true, origin: true, settings: json!({ "merge.checks": "none" }), ..Default::default() });
    let (id, conversation) = start(&w, true);
    ask(&id, Some("test-local"), Some(SUGGESTION));
    final_report(&id, "First choice.");
    let path = sw::research::report_folder(&task(&id)).join(file);
    std::fs::write(&path, "First choice.\n").unwrap();
    let first = finish(&w, &id, &conversation);
    assert_eq!(first.s("stage"), "approval", "{}", first.at("failure"));
    assert!(first.b("pr") && first.at("review").b("pass"));

    // Make `pr edit` a later operation than `pr ready`, after the task already passed review.
    sw::store::settings::change::set_value("merge.closes", &json!("23"), &sw::store::settings::lookup::Scope::task(&first)).unwrap();
    let fake = w.gh.clone();
    let triggered = std::rc::Rc::new(std::cell::Cell::new(false));
    let fired = triggered.clone();
    let task_id = id.clone();
    let old_fingerprint = first.at("review").t("choiceFingerprint");
    let changed = change.is_some();
    sw::flow::git::set_fake_gh(Some(std::rc::Rc::new(move |args| {
        if args[0] == "pr" && args[1] == command && !fired.replace(true) {
            if let Some(change) = &change { std::fs::write(&path, change).unwrap(); }
        }
        if changed && args[1] == DIRECT_MERGE {
            assert_eq!(task(&task_id).at("review").s("choiceFingerprint"), old_fingerprint,
                "pr {command} changed the draft {file}, but must keep the reviewed snapshot");
        }
        fake.run(args)
    })));

    sw::actions::finish_line::approve(&id, None, false).unwrap();
    let after = settle(&id);
    assert!(triggered.get(), "did not reach pr {command}");
    assert_eq!(after.s("stage"), "done", "{}", after.at("failure"));
    assert!(w.gh.merged.get());
    let calls = gh_log(&w);
    assert!(calls.lines().any(|line| line.starts_with(&format!("api {DIRECT_MERGE} "))
        && line.contains(&format!("sha={}", first.s("reviewedHead"))) && line.contains("merge_method=squash")), "{calls}");
    assert!(!calls.contains("pr merge"), "{calls}");
    if changed {
        assert_eq!(after.i("reviewRound"), first.i("reviewRound"));
        assert_eq!(after.s("reviewedHead"), first.s("reviewedHead"));
        assert_eq!(after.at("review").s("choiceFingerprint"), first.at("review").s("choiceFingerprint"));
        assert_eq!(std::fs::read_to_string(after.at("report").s("link")).unwrap(), "First choice.\n");
    }
}

#[test]
fn changed_choice_draft_during_pr_merge_keeps_the_reviewed_report() {
    merge_after_report_change("ready", "report.md", None);
    choice_cases(2).run(&"[a-zA-Z0-9 ]{0,48}", |choice| {
        for command in ["ready", "edit"] {
            for file in ["report.md", "report.html"] {
                merge_after_report_change(command, file, Some(format!("A changed choice during preflight {choice}")));
            }
        }
        Ok(())
    }).unwrap();
}

#[test]
fn reviewer_report_html_is_the_choice_actually_submitted() {
    for (entry, files) in [
        ("report.html", &[("report.html", "Choice in published HTML"), ("report.md", "Divergent Markdown choice")][..]),
        ("report.html", &[("report.html", "HTML only")][..]),
        ("index.html", &[("index.html", "Choice at index"), ("report.html", "Second HTML choice"), ("report.md", "Markdown choice")][..]),
        ("report.md", &[("report.md", "Markdown only")][..]),
        ("README.md", &[("README.md", "README choice")][..]),
        ("decision.htm", &[("decision.htm", "Fallback choice")][..]),
    ] {
        let w = world();
        let (id, conversation) = start(&w, true);
        ask(&id, Some("test-local"), Some(SUGGESTION));
        let folder = sw::research::report_folder(&task(&id));
        std::fs::create_dir_all(&folder).unwrap();
        for (file, text) in files { std::fs::write(folder.join(file), text).unwrap(); }
        let reviewed = finish(&w, &id, &conversation);
        assert_eq!(reviewed.at("report").s("file"), entry);
        assert!(reviewed.at("review").b("pass"));
        let state = w.state();
        let brief = state.arr("briefs").last().unwrap().as_str().unwrap();
        let matches_draft = || sw::store::reviews::recommendations::matches_draft(&reviewed, reviewed.at("review"));
        let published = Path::new(reviewed.at("report").s("link")).parent().unwrap();
        assert!(matches_draft());
        for (file, text) in files {
            assert!(brief.contains(text), "the brief skipped {file} while the board publishes {entry}");
            let path = folder.join(file);
            choice_cases(12).run(&".{0,48}", |choice| {
                std::fs::write(&path, format!("A different choice {choice}")).unwrap();
                proptest::prop_assert!(!matches_draft(), "editing {} must require a new review when submitted", file);
                proptest::prop_assert_eq!(std::fs::read_to_string(published.join(file)).unwrap(), *text);
                Ok(())
            }).unwrap();
            std::fs::write(&path, [0xff]).unwrap();
            assert!(!matches_draft(), "an unreadable {file} cannot match the review");
            std::fs::remove_file(&path).unwrap();
            assert!(!matches_draft(), "removing {file} changes the next submission");
            std::fs::write(path, text).unwrap();
            assert!(matches_draft(), "the exact reviewed report still matches");
        }
        for extra in ["report.html", "report.md"] {
            let path = folder.join(extra);
            if path.exists() { continue; }
            std::fs::write(&path, "Newly added choice").unwrap();
            assert!(!matches_draft(), "adding {extra} changes the next submission");
            std::fs::remove_file(path).unwrap();
        }
    }
}

#[test]
fn a_failed_review_with_automatic_choices_stays_in_needs_you_on_all_machines() {
    let (id, current, stale) = {
        let w = world_with(Opts { repo: true, settings: json!({ "review.rounds": 0 }), ..Default::default() });
        let (id, conversation) = start(&w, true);
        w.script(json!({ "reviewer": [{ "verdict": {
            "meets": true, "text": "Choice needs work.", "findings": [{
                "severity": "major", "subject": "The choice omits a case", "where": "assertions.txt",
                "proof": { "ran": "Read assertions.txt", "saw": "No missing input case" }
            }]
        } }] }));
        ask(&id, Some("test-local"), Some(SUGGESTION));
        final_report(&id, "Ran the empty input test.");
        let after = finish(&w, &id, &conversation);
        assert_eq!(after.at("review").at("pass"), &json!(false));
        assert_eq!(sw::shown::states::group_of(&row(&id)), "needs you");
        let current = sw::remote::door("list", &json!({})).unwrap();
        final_report(&id, "Ran the empty and missing input tests.");
        assert_eq!(sw::shown::states::group_of(&row(&id)), "needs you");
        assert!(sw::actions::finish_line::approve(&id, None, false).err().unwrap().msg.contains("last review failed"));
        let stale = sw::remote::door("list", &json!({})).unwrap();
        (id, current, stale)
    };
    let w = world_with(Opts { repo: true, settings: json!({ "board.machines": "remote-fixture" }), ..Default::default() });
    let far = crate::far::Far::new(&w.base);
    let mut board = common::board::open(&w.root, 34);
    use sw::board::update::{update, Event};
    let machines = sw::remote::machines();
    update(&mut board.s, Event::Machines(machines.clone()));
    while board.s.scope != "*" { board.press(&["alt+m"]); }
    for payload in [current, stale] {
        far.answers("remote-fixture", "list", &payload);
        let answer = sw::remote::ask_list(&machines[0], 5000);
        update(&mut board.s, Event::Remote { label: "remote-fixture".into(), answer });
        let shown = board.s.items.iter().find(|r| r.s("rid") == id).unwrap();
        assert_eq!(sw::shown::states::group_of(shown), "needs you");
        assert!(sw::store::reviews::current_review(shown).is_some());
        assert!(board.text().contains("Review failed · 1 major"), "{}", board.text());
    }
}

#[test]
fn prj106_changed_choice_before_github_queue_lands_needs_a_new_review() {
    let w = world_with(Opts { repo: true, origin: true, settings: json!({ "merge.checks": "none" }), ..Default::default() });
    let (id, conversation) = start(&w, true);
    ask(&id, Some("test-local"), Some(SUGGESTION));
    final_report(&id, "First choice.");
    let first = finish(&w, &id, &conversation);
    assert_eq!(first.s("stage"), "approval");
    assert!(first.at("review").b("pass"));
    let head = first.t("reviewedHead");
    let view = |state| json!({ "state": state, "headRefOid": head, "statusCheckRollup": [], "comments": [], "reviews": [] });
    w.gh_says(json!({ "queue": true, "head": head, "view": view("OPEN") }));
    sw::actions::finish_line::approve(&id, None, false).unwrap();
    let after_attempt = settle(&id);

    final_report(&id, "Different choice for the same commit, while GitHub reports OPEN.");
    assert!(sw::store::reviews::recommendations::covers(&after_attempt, after_attempt.at("review")));
    sw::housekeeping::poll_prs();
    settle(&id);
    // A verdict written by an older board has no saved snapshot. An external merge must not complete that task.
    let published = Path::new(first.at("report").s("link")).parent().unwrap();
    std::fs::remove_dir_all(published).unwrap();
    w.gh_says(json!({ "view": view("MERGED") }));
    sw::housekeeping::poll_prs();
    let after = settle(&id);
    assert_ne!(after.s("stage"), "done", "GitHub reported a merge at the old review round {}", first.i("reviewRound"));
    assert_eq!(after_attempt.s("stage"), "approval");
    assert!(!after_attempt.b("autoMerge") && !after_attempt.b("prMerged"));
    assert!(after_attempt.at("failure").s("detail").contains("requires a merge queue"));
    assert!(!gh_log(&w).contains("pr merge"));
    assert!(after.at("failure").s("detail").contains("snapshot is missing"));
    assert!(!after.b("cleaned"));
}
