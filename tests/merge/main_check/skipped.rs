//! The check on main is skipped when the runner that merges just checked that very content itself: the same files, onto
//! the same main, with the same command. Each of the three missing, or a value lost, and it runs as ever; for a merge,
//! a squash and a rebase, made by GitHub, in the checkout or by a push.
use super::*;
use sw::store::settings::{change::set_value, lookup::Scope};

mod after;

pub(super) const HOWS: [&str; 3] = ["merge", "squash", "rebase"];
const CI: &str = ".github/workflows/ci.yml";
/// What happens on GitHub around the merge.
#[derive(Clone, Copy, PartialEq, Debug)]
pub(super) enum Twist { None, MainMoved, OtherFiles, OtherCommand }

/// GitHub merges for real, in a clone of its own, as `how` says; its answers then name the commit it made.
pub(super) fn github(w: &World, id: &str, how: &'static str, twist: Twist) {
    let there = w.base.join("there");
    git(&w.base, &["clone", "-q", &w.base.join("origin.git").display().to_string(), &there.display().to_string()]);
    git(&there, &["config", "user.name", "GitHub"]);
    let green = json!([{ "name": "build", "conclusion": "SUCCESS" }]);
    let view = json!({ "state": "OPEN", "baseRefName": "main", "statusCheckRollup": green, "comments": [], "reviews": [], "author": { "login": "me" } });
    w.gh_says(json!({ "origin": w.base.join("origin.git").display().to_string(), "view": view, "runs": [[CI, "completed", "success", "https://github.com/o/r/actions/runs/5"]] }));
    let (gh, id) = (w.gh.clone(), id.to_string());
    sw::flow::git::set_fake_gh(Some(std::rc::Rc::new(move |a: &[String]| {
        if a.len() > 1 && a[0] == "pr" && a[1] == "merge" {
            git(&there, &["fetch", "-q", "origin"]); git(&there, &["reset", "-q", "--hard", "origin/main"]);
            let branch = format!("origin/{}", task(&id).s("branch"));
            let own = git(&there, &["rev-list", "--reverse", "--topo-order", "--no-merges", &format!("origin/main..{branch}")]);
            if twist == Twist::MainMoved { git(&there, &["commit", "-q", "--allow-empty", "-m", "someone else's, the same files"]); }
            match how {
                "merge" => { git(&there, &["merge", "-q", "--no-ff", "-m", "merged", &branch]); }
                "squash" => { git(&there, &["merge", "-q", "--squash", &branch]); git(&there, &["commit", "-qm", "merged"]); }
                _ => { git(&there, &[&["cherry-pick"][..], &own.lines().collect::<Vec<_>>()[..]].concat()); }
            }
            if twist == Twist::OtherFiles { std::fs::write(there.join("more.txt"), "x\n").unwrap(); git(&there, &["add", "-A"]); git(&there, &["commit", "-q", "--amend", "--no-edit"]); }
            if twist == Twist::OtherCommand { set_value("check.command", &json!(format!("{GREEN}; true")), &Scope::you()).unwrap(); }
            git(&there, &["push", "-q", "origin", "main"]);
            gh.cfg.borrow_mut()["view"]["mergeCommit"] = json!({ "oid": git(&there, &["rev-parse", "HEAD"]) });
        }
        gh.run(a)
    })));
}
/// A task of two commits (its first review sends it back) that merges by itself once its second review passes.
fn merged_by_itself(how: &'static str, twist: Twist, settings: Value) -> (World, Obj) {
    let mut s = json!({ "check.command": GREEN, "merge.method": how, "merge.by": "itself", "merge.checks": "none", "review.when": "changes" });
    for (k, v) in settings.as_object().unwrap() { s[k] = v.clone(); }
    let w = world_of(s, true);
    let finding = json!({ "severity": "critical", "subject": "Not yet", "where": "f.txt", "proof": { "ran": "ran it", "saw": "wrong" } });
    let says = |f: Value| json!({ "verdict": { "meets": true, "text": "Looked at it.", "findings": f } });
    let flow = "name: CI\non:\n  pull_request:\njobs:\n  build:\n    runs-on: x\n";
    w.script(json!({ "worker": [{ "files": { "f.txt": "1\n", CI: flow }, "commit": "one", "note": "Did one." }, { "files": { "f.txt": "2\n" }, "commit": "two", "note": "Did two." }], "reviewer": [says(json!([finding])), says(json!([]))] }));
    let id = w.add("Work");
    github(&w, &id, how, twist);
    delegate(&id);
    let mut t = settle(&id);
    for _ in 0..4 { if t.s("stage") != "done" { t = settle(&id); } }
    assert_eq!(t.s("stage"), "done", "{how} {twist:?}: {} {}", t.s("msg"), t.at("failure"));
    (w, t)
}
pub(super) fn skipped(t: &Obj) -> bool {
    let c = t.at("mainCheck");
    assert_eq!(c.s("commit"), t.s("mergeCommit"), "{c}");
    let said = t.s("msg").contains("check on main skipped: same files, same main and same command");
    assert_eq!(said, c.s("result") == "skipped", "{} {c}", t.s("msg"));
    assert_eq!(c.at("ms").is_number(), !said, "how long it ran, when it ran: {c}");
    said
}

#[test]
fn the_check_on_main_is_skipped_when_the_merge_made_what_the_board_just_checked() {
    for how in HOWS {
        let (w, t) = merged_by_itself(how, Twist::None, json!({}));
        assert!(skipped(&t), "{how}: {}", t.at("mainCheck"));
        assert_eq!(checks(&w), 2, "{how}: once for each round, not on main");
        assert_eq!(told(), Vec::<Vec<String>>::new());
    }
}

#[test]
fn other_files_a_main_that_moved_or_another_command_and_the_check_on_main_runs() {
    for how in HOWS { for twist in [Twist::OtherFiles, Twist::MainMoved, Twist::OtherCommand] {
        let (w, t) = merged_by_itself(how, twist, json!({}));
        assert!(!skipped(&t), "{how} {twist:?}");
        assert_eq!((t.at("mainCheck").s("result"), checks(&w)), ("green", 3), "{how} {twist:?}");
    } }
}

#[test]
fn after_a_shorter_check_of_a_fix_round_the_check_on_main_runs() {
    for how in HOWS {
        let (w, t) = merged_by_itself(how, Twist::None, json!({ "merge.checks": "github", "check.again": "echo short >> \"$HERDR_PROJECTS_REPO/../short.log\"" }));
        assert_eq!(read(&w.base.join("short.log")), "short\n", "{how}: the second round ran the shorter one");
        assert!(!skipped(&t), "{how}");
        assert_eq!(checks(&w), 2, "{how}: the first round, then main");
    }
}

#[test]
fn a_check_that_changed_files_of_the_repo_did_not_prove_what_merges() {
    for how in HOWS {
        let (_w, t) = merged_by_itself(how, Twist::None, json!({ "check.command": "echo x >> f.txt" }));
        assert!(!skipped(&t), "{how}");
    }
}

/// Approved with main moved since its check: the runner that merges brings main in and checks again itself.
fn approved_behind(how: &'static str, anyway: bool) -> (World, Obj) {
    let w = world_of(json!({ "check.command": GREEN, "merge.method": how, "merge.checks": "none" }), true);
    let id = to_approval(&w, "Work");
    github(&w, &id, how, Twist::None);
    let there = w.base.join("there");
    std::fs::write(there.join("other.txt"), "x\n").unwrap();
    git(&there, &["add", "-A"]); git(&there, &["commit", "-qm", "other"]); git(&there, &["push", "-q", "origin", "main"]);
    finish_line::approve(&id, None, anyway).unwrap();
    let t = settle(&id);
    assert_eq!(t.s("stage"), "done", "{how}: {}", t.at("failure"));
    (w, t)
}

#[test]
fn a_merge_checked_again_after_its_yes_skips_it_but_never_one_approved_anyway() {
    for how in HOWS {
        let (w, t) = approved_behind(how, false);
        assert!(skipped(&t), "{how}: {}", t.at("mainCheck"));
        assert_eq!(checks(&w), 2, "{how}");
        drop(w);
        let (w, t) = approved_behind(how, true);
        assert!(!skipped(&t), "{how}, --anyway");
        assert_eq!(checks(&w), 3, "{how}, --anyway");
    }
}

#[test]
fn a_merge_made_by_another_runner_than_the_check_knows_nothing_of_it_whatever_the_task_s_file_says() {
    for how in HOWS {
        let w = world_of(json!({ "check.command": GREEN, "merge.method": how }), false);
        let id = to_approval(&w, "Work");
        assert_eq!(task(&id).at("checkPassed").s("with"), GREEN, "the task's own file does name it");
        finish_line::approve(&id, None, false).unwrap();
        assert!(!skipped(&settle(&id)), "{how}");
        assert_eq!(checks(&w), 2, "{how}");
    }
}

#[test]
fn a_merge_in_the_checkout_and_a_push_to_a_named_branch_skip_it_too() {
    for how in HOWS { for named in [false, true] {
        let mut s = json!({ "check.command": GREEN, "merge.method": how, "merge.by": "itself" });
        if named { s["merge.pr"] = json!(false); s["workspace.from"] = json!("develop"); }
        let w = world_of(s, named);
        if named { git(&w.root, &["push", "-q", "origin", "main:develop"]); }
        let id = w.add("Work");
        w.script(json!({ "worker": [{ "files": { "f.txt": "v1\n" }, "commit": "v1", "note": "Did v1." }] }));
        delegate(&id);
        let t = settle(&id);
        assert_eq!(t.s("stage"), "done", "{}", t.at("failure"));
        assert!(skipped(&t), "{how}, named: {named}");
        assert_eq!(checks(&w), 1, "{how}, named: {named}");
    } }
}
