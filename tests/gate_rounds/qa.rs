//! The fidelity QA (docs/qa.md): an agent that is neither the author nor the reviewer holds the work against its plan;
//! its verdict is information on the task and the pull request, and it blocks neither approve nor the merge.
use crate::common;
use common::*;
use serde_json::{json, Value};
use sw::actions::finish_line::approve;
use sw::json::*;

mod cites;
mod exact;
mod kept;
mod notes;
mod plan;
mod proof_at;

fn pass() -> Value { json!({ "verdict": { "meets": true, "text": "Looked at it.", "findings": [] } }) }
fn work(n: i64) -> Value { json!({ "files": { "f.txt": format!("{n}\n") }, "commit": format!("v{n}"), "note": format!("Did v{n}.") }) }
fn gap() -> Value { json!({ "qa": { "elements": [{ "element": "Critère 1", "proof": "aucun test", "status": "manquant" }] } }) }
fn itself(more: Value) -> World {
    let mut s = json!({ "merge.by": "itself" });
    for (k, v) in more.as_object().cloned().unwrap_or_default() { s[k] = v; }
    world_with(Opts { repo: true, settings: s, ..Default::default() })
}
/// The agents started, by the end of their names: the author, `r` the reviewer, `q` the QA.
fn started(w: &World) -> Vec<String> {
    calls(w).iter().filter(|c| c.starts_with("agent start")).map(|c| { let n = c.split(' ').nth(2).unwrap_or("").to_string(); n.rsplit('-').next().filter(|x| ["r", "q"].contains(x)).unwrap_or("author").to_string() }).collect()
}
fn until(id: &str, want: &str) -> Obj { let mut t = settle(id); for _ in 0..6 { if t.s("stage") != want { t = settle(id); } } assert_eq!(t.s("stage"), want, "{} {}", t.s("msg"), t.at("failure")); t }

#[test]
fn a_gap_with_a_passed_review_merges_by_itself_and_its_verdict_is_on_the_task_and_the_pull_request() {
    // WRK-11, 26/11: a passed review held back for « hors plan » on the ticket's own files
    let w = world_with(Opts { repo: true, origin: true, settings: json!({ "merge.by": "itself", "review.total": 2 }), ..Default::default() });
    w.gh_says(json!({ "origin": w.base.join("origin.git").display().to_string() }));
    w.script(json!({ "worker": [work(1)], "reviewer": [pass()], "qa": [gap()] }));
    let id = w.add("QA informative");
    delegate(&id);
    let t = until(&id, "done");
    assert_eq!(started(&w), ["author", "r", "q"], "one QA after the review, and nothing goes back to the author");
    assert_eq!((t.at("qa").at("conform"), t.at("qa").arr("gaps").len()), (&json!(false), 1), "{}", t.at("qa"));
    assert!(t.at("autoRounds").is_null() || t.at("autoRounds").i("n") == 0, "no round counted: {}", t.at("autoRounds"));
    assert!(gh_log(&w).contains("pr merge"), "{}", gh_log(&w));
    let log = gh_log(&w);
    assert!(log.contains("**QA de fidélité · 1 écart(s)**") && log.contains("pour information") && log.contains("- Critère 1 : manquant. Constat : aucun test"), "{log}");
}

#[test]
fn a_gap_waits_for_your_yes_only_where_the_task_would_anyway_and_says_its_gaps_for_information() {
    let w = itself(json!({ "merge.by": "you" }));
    w.script(json!({ "worker": [work(1)], "qa": [gap()] }));
    let id = w.add("Waits");
    delegate(&id);
    let t = until(&id, "approval");
    assert!(t.s("msg").contains("Fidelity QA: 1 gap(s), for information."), "{}", t.s("msg"));
    assert_eq!(started(&w), ["author", "r", "q"]);
    approve(&id, None, false).unwrap();
    until(&id, "done");
    assert!(w.root.join("f.txt").exists());
}

#[test]
fn a_commit_added_after_the_verdict_is_reviewed_and_held_to_the_plan_again_then_merges_with_its_gap() {
    let w = itself(json!({ "merge.by": "you" }));
    w.script(json!({ "worker": [work(1)], "qa": [{ "qa": {} }, gap()] }));
    let id = w.add("More after it");
    delegate(&id);
    let t = until(&id, "approval");
    let first = t.t("reviewedHead");
    assert_eq!((t.at("qa").t("head"), t.at("qa").b("conform")), (first.clone(), true), "its verdict: the head it is of");
    let tree = std::path::PathBuf::from(t.s("worktree"));
    std::fs::write(tree.join("more.txt"), "more\n").unwrap();
    git(&tree, &["add", "-A"]); git(&tree, &["commit", "-qm", "more"]);
    let head = git(&tree, &["rev-parse", "HEAD"]).trim().to_string();
    approve(&id, None, false).unwrap();
    let t = until(&id, "done");
    assert_eq!((t.at("qa").t("head"), t.at("qa").at("conform")), (head.clone(), &json!(false)), "held against the plan again");
    assert!(head != first && w.root.join("more.txt").exists(), "the new head merged under your yes");
    assert_eq!(started(&w), ["author", "r", "q", "r", "q"]);
}

#[test]
fn approve_asks_for_no_conform_verdict_and_a_risky_task_still_waits_for_jean() {
    let w = itself(json!({ "merge.by": "itself", "review.rounds": 0 }));
    std::fs::write(w.root.join(".risk-paths"), "f.txt\n").unwrap(); git(&w.root, &["commit", "-qam", "declared"]);
    w.script(json!({ "worker": [work(1)], "qa": [gap()] }));
    let id = w.add("Not conform");
    delegate(&id);
    let t = until(&id, "approval");
    assert_eq!((t.at("risk").s("class"), t.at("qa").b("conform")), ("risqué", false), "risky: it waits for Jean, as before");
    // a session's approve, --anyway or not, is refused as risky: the QA says nothing of it
    sw::who_speaks::set_terminal(Some(false));
    for anyway in [false, true] { let e = approve(&id, None, anyway).unwrap_err().msg; assert!(e.contains("Jean") && !e.contains("fidelity"), "{e}"); }
    sw::who_speaks::set_terminal(Some(true));
    // Jean's own yes, with no --anyway
    approve(&id, None, false).unwrap();
    until(&id, "done");
    assert!(w.root.join("f.txt").exists());
}

#[test]
fn a_session_approves_an_ordinary_task_with_a_gap() {
    let w = itself(json!({ "merge.by": "you", "review.rounds": 0 }));
    w.script(json!({ "worker": [work(1)], "qa": [gap()] }));
    let id = w.add("Ordinary gap");
    delegate(&id);
    assert_eq!(until(&id, "approval").at("risk").s("class"), "ordinaire");
    // malformed: approve does not look at it
    sw::store::tasks::patch(&id, |t| t.put("qa", json!("conform"))).unwrap();
    sw::who_speaks::set_terminal(Some(false));
    let said = approve(&id, None, false);
    sw::who_speaks::set_terminal(Some(true));
    said.unwrap();
    until(&id, "done");
    assert!(w.root.join("f.txt").exists());
}

#[test]
fn the_qa_runs_also_where_nothing_is_reviewed_and_a_task_with_no_verdict_merges_without_one() {
    let w = itself(json!({ "review.when": "never" }));
    w.script(json!({ "worker": [work(1)] }));
    let id = w.add("Never reviewed");
    delegate(&id);
    until(&id, "done");
    assert_eq!(started(&w), ["author", "q"]);
    // one that waited from before there was a QA: merged as it is
    let w = { drop(w); itself(json!({ "merge.by": "you" })) };
    w.script(json!({ "worker": [work(1)] }));
    let id = w.add("From before");
    delegate(&id);
    until(&id, "approval");
    sw::store::tasks::patch(&id, |t| { t.put("qa", Value::Null); t.put("settings", json!({ "merge.by": "itself" })); }).unwrap();
    sw::housekeeping::housekeeping(&w.socket, sw::housekeeping::Force::Yes);
    until(&id, "done");
    assert_eq!(started(&w).iter().filter(|x| *x == "q").count(), 1, "no QA run again before the merge");
}

/// A task of the plan `text`, outside the repo.
fn planned(w: &World, text: &str, more: &[&str]) -> String {
    let file = w.base.join("prd.md");
    std::fs::write(&file, text).unwrap();
    let (root, file) = (w.root_str(), file.display().to_string());
    let mut a = vec!["add", "Planned", "--repo", root.as_str(), "--plan", file.as_str()];
    a.extend(more);
    let p = sw::cli::flags::parse(&a.iter().map(|s| s.to_string()).collect::<Vec<_>>());
    sw::cli::tasks::command("add", &p).unwrap().0.t("id")
}
const PRD: &str = "# PRD\n\n- CS1 : le montant est affiché\n";
fn rows(list: &[(&str, &str, &str)]) -> Value { json!({ "qa": { "elements": list.iter().map(|(e, p, s)| json!({ "element": e, "proof": p, "status": s })).collect::<Vec<_>>() } }) }

#[test]
fn the_qa_command_reads_the_plan_and_the_matrix_and_whatever_it_says_the_task_merges() {
    let cs1 = || rows(&[("CS1 le montant", "test x | passe", "conforme")]);
    for code in [0, 1, 2, 127] {
        let w = itself(json!({}));
        let cmd = w.base.join("qa.sh");
        std::fs::write(&cmd, format!("#!/bin/sh\ncat \"$1\" \"$2\" > '{0}/seen'\necho said it\nexit {code}\n", w.base.display())).unwrap();
        w.script(json!({ "worker": [work(1)], "qa": [cs1()] }));
        let id = planned(&w, PRD, &[]);
        sw::store::settings::change::set_value("qa.command", &json!(format!("sh {}", cmd.display())), &sw::store::settings::lookup::Scope::repo("proj")).unwrap();
        delegate(&id);
        let t = until(&id, "done");
        let seen = read(&w.base.join("seen"));
        assert!(seen.starts_with(PRD) && seen.contains("| CS1 le montant | test x / passe | conforme |"), "{seen}");
        assert_eq!(started(&w).len(), 3, "{code}: nothing goes back");
        assert!(w.root.join("f.txt").exists(), "{code}");
        let q = t.at("qa");
        match code {
            0 => assert!(q.b("conform"), "{q}"),
            1 => assert!(!q.b("conform") && text(&q.arr("gaps")[0]).contains("said it"), "{q}"),
            _ => assert!(q.s("error").contains(&format!("code {code}")), "{q}"),
        }
    }
    // not for a plan without criteria: the matrix alone
    let w = itself(json!({ "qa.command": "exit 2;" }));
    w.script(json!({ "worker": [work(1)], "qa": [rows(&[("Critère 1", "test vert", "conforme")])] }));
    let id = planned(&w, "# Ticket\n\n- [ ] Critère 1\n", &[]);
    delegate(&id);
    assert!(until(&id, "done").at("qa").b("conform"));
}

#[test]
fn a_qa_command_without_its_key_gives_no_verdict_says_why_and_the_task_merges() {
    let w = itself(json!({}));
    let cmd = w.base.join("jev.sh");
    std::fs::write(&cmd, "[ -n \"$NO_SUCH_KEY_61\" ] || { echo \"qa-jev : Jev n'a pas tourné (TYPESAFE_API_KEY absente).\" >&2; exit 2; }\n").unwrap();
    let id = planned(&w, PRD, &[]);
    sw::store::settings::change::set_value("qa.command", &json!(format!("sh {}", cmd.display())), &sw::store::settings::lookup::Scope::repo("proj")).unwrap();
    w.script(json!({ "worker": [work(1)], "qa": [rows(&[("CS1", "test x passe", "conforme")])] }));
    delegate(&id);
    let t = until(&id, "done");
    assert!(t.at("qa").s("error").contains("TYPESAFE_API_KEY absente") && w.root.join("f.txt").exists(), "{}", t.at("qa"));
}

#[test]
fn a_verdict_that_leaves_something_out_is_no_verdict_and_a_file_no_element_justifies_is_a_gap() {
    use sw::qa::{gaps, read as verdict};
    let head = "abcdef1234567";
    let files = ["f.txt".to_string()];
    let base = json!({ "commit": head, "elements": [{ "element": "CS1 x", "proof": "p", "status": "conforme" }], "files": [{ "path": "f.txt", "element": "CS1" }] });
    let of = |f: &dyn Fn(&mut Value)| { let mut v = base.clone(); f(&mut v); verdict(&v.to_string(), head, &files, &["CS1".to_string()]) };
    assert!(gaps(&of(&|_| {}).unwrap().unwrap()).is_empty());
    let bad: [&dyn Fn(&mut Value); 9] = [&|v| v["elements"] = json!([]), &|v| v["elements"] = json!("all"), &|v| v["files"] = Value::Null, &|v| v["files"] = json!([]), &|v| v["elements"][0]["status"] = json!("ok"),
        &|v| v["elements"][0]["status"] = Value::Null, &|v| v["elements"][0]["element"] = json!(" "), &|v| v["elements"][0]["element"] = json!("CS12 x"), &|v| v["elements"] = json!([null])];
    for (i, f) in bad.iter().enumerate() { assert!(of(f).is_err(), "{i}"); }
    // a file is justified by a row of the matrix (qa/cites.rs), and a row by the plan
    assert!(of(&|v| v["elements"].as_array_mut().unwrap().push(json!({ "element": "CS999 y", "proof": "p", "status": "conforme" }))).is_err(), "no such criterion in the plan");
    assert!(verdict("not json", head, &files, &[]).is_err());
    assert!(of(&|v| v["commit"] = json!("0123456789")).unwrap().is_none(), "another commit's is ignored");
    assert!(of(&|v| v["commit"] = Value::Null).unwrap().is_none());
    for f in [(&|v: &mut Value| v["files"][0]["element"] = json!("")) as &dyn Fn(&mut Value), &|v| v["files"][0]["element"] = json!("Hors plan"), &|v| v["files"][0]["element"] = Value::Null] { assert_eq!(gaps(&of(f).unwrap().unwrap()), ["f.txt : hors plan, aucun élément du plan ne justifie ce fichier"]); }
    for f in [(&|v: &mut Value| v["elements"][0]["proof"] = json!(" ")) as &dyn Fn(&mut Value), &|v| v["elements"][0]["status"] = json!("différent")] { assert_eq!(gaps(&of(f).unwrap().unwrap()).len(), 1); }
    // on a task: asked once more, then no verdict, said on the task, and it merges
    let w = itself(json!({}));
    w.script(json!({ "worker": [work(1)], "qa": [{ "qa": { "files": [] } }, { "qa": { "files": [] } }] }));
    let id = w.add("Left out");
    delegate(&id);
    let t = until(&id, "done");
    assert!(t.at("qa").s("error").contains("f.txt is in the diff and not in the matrix"), "{}", t.at("qa"));
    assert_eq!(started(&w), ["author", "r", "q", "q"]);
    assert!(w.root.join("f.txt").exists());
}

#[test]
fn the_verdict_is_in_the_tasks_artifacts_with_its_head_and_a_comment_of_the_pull_request_and_the_brief_names_its_plan() {
    let w = world_with(Opts { repo: true, origin: true, ..Default::default() });
    w.script(json!({ "worker": [work(1)] }));
    let id = w.add("With a PR");
    delegate(&id);
    let t = until(&id, "approval");
    let head = t.t("reviewedHead");
    let art = sw::store::files::artifacts_dir(&id).join("qa");
    let v: Value = serde_json::from_str(&read(&art.join("verdict.json"))).unwrap();
    assert_eq!((v.s("head"), v.at("conform"), v.s("plan")), (head.as_str(), &json!(true), "sans --plan : description de la PR"));
    assert!(read(&art.join("matrice.md")).contains("| f.txt | La tâche |"));
    let log = gh_log(&w);
    assert!(log.contains(&format!("pr comment 7 --body **QA de fidélité · conforme** · `{head}`")) && log.contains("sans --plan : description de la PR"), "{log}");
    let brief = sw::finish::qa_brief::qa_brief(&t, &art, &art.join("plan.md"), "plan : x.md", &head, "a...HEAD", false);
    for x in ["plan.md (plan : x.md)", "acceptance criterion", "`CSn`", "`EXn`", "hors plan", "do not run the app again unless", "out of scope", "say it in `notes`"] { assert!(brief.contains(x), "{x}"); }
    let brief = sw::finish::qa_brief::qa_brief(&t, &art, &art.join("plan.md"), "p", &head, "a...HEAD", true);
    assert!(brief.contains("its design, its tasks and its frozen tests") && !brief.contains("execution ticket"));
}

#[test]
fn a_sessions_anyway_never_overrides_a_failed_review_of_an_ordinary_task_and_yours_does() {
    let w = itself(json!({ "merge.by": "you", "review.rounds": 0 }));
    let major = json!({ "verdict": { "meets": false, "text": "No.", "findings": [{ "severity": "major", "subject": "Wrong", "where": "f.txt", "proof": { "ran": "ran it", "saw": "it is wrong" } }] } });
    w.script(json!({ "worker": [work(1)], "reviewer": [major] }));
    let id = w.add("Failed review");
    delegate(&id);
    assert_eq!(until(&id, "approval").at("risk").s("class"), "ordinaire");
    sw::who_speaks::set_terminal(Some(false));
    let plain = approve(&id, None, false).unwrap_err().msg;
    let anyway = approve(&id, None, true).unwrap_err().msg;
    sw::who_speaks::set_terminal(Some(true));
    assert!(plain.contains("last review failed"), "{plain}");
    assert!(anyway.contains("--anyway") && anyway.contains("Jean"), "{anyway}");
    assert!(!w.root.join("f.txt").exists());
    approve(&id, None, true).unwrap();
    until(&id, "done");
    assert!(w.root.join("f.txt").exists());
}
