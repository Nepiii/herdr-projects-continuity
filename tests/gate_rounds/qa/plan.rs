//! The fidelity QA: the plan stays as it was but for its amendments, in the repo or as a copy.
use super::*;
use crate::common;
use common::*;
use serde_json::json;
use sw::json::*;

#[test]
fn a_plan_changed_but_by_an_amendment_at_its_end_is_a_gap_and_an_amended_one_is_read_at_the_head() {
    use sw::task_plan::{fingerprint, intact};
    let fp = fingerprint(PRD);
    let amended = format!("{PRD}\n## Amendement A1\n\nLe 24/11 : CS1.\n\n### Preuve\n\nx\n\n## Amendement A2 à confirmer\n\ny\n");
    for (text, ok) in [(PRD.to_string(), true), (amended.clone(), true), (format!("{PRD}Amendement A1 : CS1\n"), true), (PRD.replace("montant", "nom"), false), (format!("{PRD}\nUne ligne.\n"), false), (String::new(), false),
        (format!("{amended}\n## 4. Hors périmètre\n\nrien\n"), false), (format!("## Amendement A1\n\nx\n\n{PRD}"), false), (amended.replace("montant", "nom"), false), (format!("{PRD}\n## Amendement B\n"), false)] { assert_eq!(intact(&text, &fp), ok, "{text}"); }
    assert!(intact(&format!("{PRD}## Amendement A1\n"), &fingerprint(PRD.trim_end())), "with or without its last newline");
    // in the branch: a file of the repo
    for (now, gone, conform) in [(PRD.replace("montant", "nom"), false, false), (amended.clone(), false, true), (String::new(), true, false)] {
        let w = itself(json!({ "merge.by": "you", "review.rounds": 0 }));
        std::fs::write(w.root.join("prd.md"), PRD).unwrap(); git(&w.root, &["add", "-A"]); git(&w.root, &["commit", "-qm", "plan"]);
        let root = w.root_str();
        let p = sw::cli::flags::parse(&["add", "T", "--repo", &root, "--plan", "prd.md"].map(String::from));
        let id = sw::cli::tasks::command("add", &p).unwrap().0.t("id");
        let work = if gone { json!({ "git": [["rm", "-q", "prd.md"], ["commit", "-qm", "v1"]], "note": "Did." }) } else { json!({ "files": { "prd.md": now }, "commit": "v1", "note": "Did." }) };
        w.script(json!({ "worker": [work], "qa": [rows(&[("CS1", "vu", "conforme")])] }));
        delegate(&id);
        let t = until(&id, "approval");
        assert_eq!(t.at("qa").b("conform"), conform, "{}", t.at("qa"));
        if !conform { assert!(text(&t.at("qa").arr("gaps")[0]).starts_with("plan modifié"), "{}", t.at("qa")); assert!(!started(&w).contains(&"q".to_string())); }
        else { assert_eq!(sw::task_plan::read(&t, t.s("reviewedHead")).unwrap().unwrap(), amended, "what the class of risk reads at that head"); }
    }
}

#[test]
fn a_proposition_holds_a_copy_of_its_plan_and_has_a_qa_of_its_own_with_no_command_and_a_build_keeps_that_copy() {
    let w = itself(json!({ "qa.command": "exit 2;", "merge.by": "you", "review.rounds": 0 }));
    std::fs::write(w.root.join(".risk-paths"), "@proposition changes/\n").unwrap(); git(&w.root, &["commit", "-qam", "declared"]);
    let of = |text: &str| json!({ "files": { "changes/x/prd.md": text, "changes/x/design.md": "d\n" }, "commit": "p", "note": "Proposed." });
    let cs1 = || rows(&[("CS1", "design.md:1", "conforme")]);
    w.script(json!({ "worker": [of(PRD)], "qa": [cs1()] }));
    let first = planned(&w, PRD, &["--proposition"]);
    delegate(&first);
    let t = until(&first, "approval");
    assert!(t.at("qa").b("conform"), "{}", t.at("qa"));
    approve(&first, None, false).unwrap();
    until(&first, "done");
    // its build takes the copy away, the file outside the repo as it was: a gap, not the step failed
    w.script(json!({ "worker": [{ "git": [["rm", "-q", "changes/x/prd.md"], ["commit", "-qm", "gone"]], "note": "Built." }] }));
    sw::store::settings::change::unset_value("qa.command", &sw::store::settings::lookup::Scope::you()).unwrap();
    let id = planned(&w, PRD, &[]);
    delegate(&id);
    let t = until(&id, "approval");
    assert!(!t.at("qa").b("conform") && text(&t.at("qa").arr("gaps")[0]).contains("changes/x/prd.md is gone"), "{}", t.at("qa"));
    // its build: the copy changed is a gap, amended it is not; another proposition whose copy is another text
    for (more, text, conform) in [(vec![], PRD.replace("montant", "nom"), false), (vec![], format!("{PRD}\n## Amendement A1\n\nx\n"), true), (vec!["--proposition"], PRD.replace("CS1", "CS2"), false)] {
        let file = if more.is_empty() { "changes/x/prd.md" } else { "changes/y/prd.md" };
        w.script(json!({ "worker": [{ "files": { file: text }, "commit": "b", "note": "Built." }], "qa": [cs1()] }));
        sw::store::settings::change::unset_value("qa.command", &sw::store::settings::lookup::Scope::you()).unwrap();
        let id = planned(&w, PRD, &more);
        delegate(&id);
        let t = until(&id, "approval");
        assert_eq!(t.at("qa").b("conform"), conform, "{more:?} {}", t.at("qa"));
    }
}
