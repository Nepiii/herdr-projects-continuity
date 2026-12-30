//! GitHub's checks refused the pull request's description only: the agent corrects it and finishes
//! again on the same commit. The check, the review, the risk review and the QA are kept, and the merge waits for
//! GitHub's checks, run again; anything else changed, or any doubt, and all is done again (finish/text_only.rs).
use crate::common;
use common::*;
use serde_json::{json, Value};
use sw::actions::finish_line;
use sw::housekeeping::poll_prs;
use sw::json::*;
use sw::land::old_red::RESTART_MS;
use sw::store::settings::{change::set_value, lookup::Scope};
use sw::store::tasks::{update, Change};

/// A run of GitHub's that a later one replaced (land/superseded.rs).
mod replaced;

const CI: &str = ".github/workflows/ci.yml";
const FLOW: &str = "name: CI\non:\n  pull_request:\n    types: [opened, synchronize, reopened, edited]\njobs:\n  text:\n    runs-on: x\n";
fn pass() -> Value { json!({ "verdict": { "meets": true, "text": "Looked at it.", "findings": [] } }) }
/// Its program has the guard of the board's own folder (the tests turn its launch hooks off by default).
fn guard(on: bool) { if on { unsafe { std::env::remove_var("HERDR_PROJECTS_NO_HOOK") } } else { unsafe { std::env::set_var("HERDR_PROJECTS_NO_HOOK", "1") } } }
fn text_world(more: Value) -> World {
    let mut s = json!({ "check.command": "echo ran >> \"$HOME/checks.log\"", "review.when": "changes" });
    for (k, v) in more.as_object().cloned().unwrap_or_default() { s[k] = v; }
    let w = world_with(Opts { repo: true, origin: true, settings: s, ..Default::default() });
    guard(true);
    w
}
fn checked(w: &World) -> usize { read(&w.base.join("home/checks.log")).lines().count() }
fn started(w: &World, role: &str) -> usize { calls(w).iter().filter(|c| regex::Regex::new(&format!(r"^agent start \S+-{role} ")).unwrap().is_match(c)).count() }
fn merged(w: &World) -> bool { gh_log(w).lines().any(|l| l.starts_with("pr merge")) }
fn job(run: u32, conclusion: &str) -> Value { json!({ "__typename": "CheckRun", "name": "text", "workflowName": "CI", "status": if conclusion.is_empty() { "IN_PROGRESS" } else { "COMPLETED" }, "conclusion": conclusion, "detailsUrl": format!("https://github.com/o/r/actions/runs/{run}/job/{run}0") }) }
fn run(n: u32, conclusion: &str) -> Value { json!([CI, if conclusion.is_empty() { "in_progress" } else { "completed" }, conclusion.to_lowercase(), format!("https://github.com/o/r/actions/runs/{n}"), "CI", "pull_request", "work/1", n.to_string(), "7"]) }
/// What GitHub shows of the commit: each run of the workflow with its one job, `(run, conclusion)`.
fn github(w: &World, runs: &[(u32, &str)]) {
    let jobs: serde_json::Map<String, Value> = runs.iter().map(|(n, c)| (n.to_string(), json!([["text", "completed", c.to_lowercase(), format!("https://github.com/o/r/actions/runs/{n}/job/{n}0")]]))).collect();
    w.gh_says(json!({ "origin": w.base.join("origin.git").display().to_string(), "log": "text\tcheck\tthe line Demande is missing", "jobs": jobs, "runs": runs.iter().map(|(n, c)| run(*n, c)).collect::<Vec<_>>(),
        "view": { "state": "OPEN", "statusCheckRollup": runs.iter().map(|(n, c)| job(*n, c)).collect::<Vec<_>>(), "comments": [], "reviews": [], "author": { "login": "me" } } }));
}
/// The task approved, refused by GitHub for its text, and back with its agent, which has done `then` in its turn.
fn refused(w: &World, file: &str) -> String {
    w.script(json!({ "worker": [{ "files": { file: "v1\n", CI: FLOW }, "commit": "v1", "note": "Did v1." }], "reviewer": [pass(), pass()], "risk": [pass(), pass()], "qa": [{ "qa": {} }, { "qa": {} }] }));
    let id = w.add("Fix it");
    delegate(&id);
    let t = settle(&id);
    assert_eq!(t.s("stage"), "approval", "{} {}", t.s("msg"), t.at("failure"));
    assert_eq!((checked(w), t.i("reviewRound")), (1, 1));
    assert_eq!(t.at("verified").s("head"), t.s("reviewedHead"), "what was verified is kept: {}", t.at("verified"));
    github(w, &[(11, "FAILURE")]);
    // of that commit only: a newer one has its own run, not through yet
    let head = t.t("prHead");
    { let mut c = w.gh.cfg.borrow_mut(); c["view"]["headRefOid"] = json!(head); c["runsHead"] = json!(head); c["newer"] = json!([job(21, "")]); }
    id
}
/// The approval, whose merge finds the refusal and sends it; the agent then finishes with `step`.
fn finishes(w: &World, id: &str, step: Value) -> Obj {
    let mut s = w.fake.script.borrow().clone();
    s["worker"] = json!([step]);
    w.script(s);
    finish_line::approve(id, None, false).unwrap();
    settle(id)
}
fn text() -> Value { json!({ "note": "Corrected the description." }) }
#[track_caller]
fn kept(w: &World, t: &Obj) { assert_eq!((checked(w), t.i("reviewRound"), started(w, "r")), (1, 1, 1), "{}", t.s("msg")); }

#[test]
fn the_text_corrected_keeps_the_check_and_the_review_and_merges_once_github_is_green() {
    let w = text_world(json!({}));
    let id = refused(&w, "f.txt");
    let qa = started(&w, "q");
    let t = finishes(&w, &id, text());
    let sent = prompts(&w, t.at("link").s("pane")).last().cloned().unwrap_or_default();
    assert!(sent.contains("with no new commit, then finish again"), "{sent}");
    kept(&w, &t);
    assert_eq!(started(&w, "q"), qa, "nor the QA");
    assert_eq!(t.s("stage"), "merging", "{} {}", t.s("msg"), t.at("failure"));
    assert!(!merged(&w), "still red: {}", gh_log(&w));
    assert!(t.s("msg").starts_with("Waiting for GitHub checks · 0 of 1 passed · check, review 1"), "{}", t.s("msg"));
    assert!(t.s("msg").ends_with("kept: same commit, main and settings, only the pull request's text changed"), "{}", t.s("msg"));
    assert_eq!(row(&id).s("state"), "working", "waiting on GitHub is not waiting on you");
    // still red from before: neither a pass nor a new failure
    let told = prompts(&w, t.at("link").s("pane")).len();
    poll_prs(); let t = settle(&id);
    assert_eq!((t.s("stage"), prompts(&w, t.at("link").s("pane")).len()), ("merging", told)); assert!(!merged(&w));
    // run again: running, then green beside the old red one, which GitHub keeps in its list
    github(&w, &[(11, "FAILURE"), (12, "")]);
    poll_prs(); let t = settle(&id);
    assert_eq!(t.s("stage"), "merging"); assert!(t.s("msg").contains("kept: same commit"), "{}", t.s("msg")); assert!(!merged(&w));
    github(&w, &[(11, "FAILURE"), (12, "SUCCESS")]);
    poll_prs(); let t = settle(&id);
    assert_eq!(t.s("stage"), "done", "{} {}", t.s("msg"), t.at("failure")); assert!(merged(&w));
    kept(&w, &t);
    assert_eq!(t.arr("reviews")[0].arr("kept").len(), 1, "the review says why it stands: {}", t.at("reviews"));
}

#[test]
fn github_red_again_after_the_correction_goes_back_to_the_agent_and_nothing_merges() {
    let w = text_world(json!({}));
    let id = refused(&w, "f.txt");
    let t = finishes(&w, &id, text());
    assert_eq!(t.s("stage"), "merging", "{}", t.s("msg"));
    let told = prompts(&w, t.at("link").s("pane")).len();
    let mut s = w.fake.script.borrow().clone(); s["worker"] = json!([text()]); w.script(s);
    github(&w, &[(11, "FAILURE"), (12, "FAILURE")]);
    poll_prs(); let t = settle(&id);
    assert_eq!(prompts(&w, t.at("link").s("pane")).len(), told + 1, "the new failure is told once: {}", t.s("msg"));
    assert!(!merged(&w)); assert_eq!(t.i("prRounds"), 2);
    // corrected a second time: kept again, on the same proof
    kept(&w, &t);
    assert_eq!(t.s("stage"), "merging", "{}", t.s("msg"));
}

/// Something else than the text changed (`how`), and the agent finishes with `step`: all is done again.
#[track_caller]
fn redone(name: &str, settings: Value, step: Value, how: impl FnOnce(&World, &str)) {
    let w = text_world(settings);
    let id = refused(&w, "f.txt");
    how(&w, &id);
    let t = finishes(&w, &id, step);
    assert_eq!(checked(&w), 2, "{name}: checked again: {}", t.s("msg"));
    assert!(t.at("prFailure").at("keptAt").is_null(), "{name}");
    assert!(!merged(&w), "{name}");
}
fn set(key: &str, v: Value) { set_value(key, &v, &Scope::you()).unwrap(); }

#[test]
fn a_changed_file_committed_or_not_has_all_done_again() {
    redone("committed", json!({}), json!({ "files": { "f.txt": "v2\n" }, "commit": "v2", "note": "Did v2." }), |_, _| {});
    redone("not committed", json!({}), json!({ "files": { "f.txt": "v2\n" }, "note": "Did v2." }), |_, _| {});
    redone("a commit that changes no file", json!({}), text(), |w, id| { let t = std::path::PathBuf::from(task(id).s("worktree")); let _ = w; git(&t, &["commit", "-q", "--allow-empty", "-m", "again"]); });
}
/// The refusal is with the agent; then `how`, and its turn ends with nothing changed.
#[track_caller]
fn redone_after(name: &str, how: impl FnOnce(&World, &str), reviews: i64) {
    let w = text_world(json!({}));
    let id = refused(&w, "f.txt");
    let mut s = w.fake.script.borrow().clone();
    s["worker"] = json!([{ "note": null, "status": "working" }]);
    w.script(s);
    finish_line::approve(&id, None, false).unwrap();
    let t = settle(&id);
    assert_eq!((t.s("stage"), checked(&w)), ("working", 1), "{name}: {}", t.s("msg"));
    assert!(!t.at("prFailure").arr("ids").is_empty(), "{name}: {}", t.at("prFailure"));
    how(&w, &id);
    leaves_note(&id, "Corrected the description.");
    ready(&id);
    set_status(&w, t.at("link").s("pane"), "idle");
    let t = settle(&id);
    assert_eq!((checked(&w), t.i("reviewRound")), if reviews == 0 { (1, 1) } else { (2, reviews) }, "{name}: {} {}", t.s("stage"), t.s("msg"));
    assert_eq!(t.at("prFailure").at("keptAt").is_null(), reviews != 0, "{name}"); assert!(!merged(&w), "{name}");
}
fn put(id: &str, f: impl Fn(&mut Obj)) { update(id, |t| { f(t); Ok(Change::Write) }).unwrap(); }

#[test]
fn each_other_change_or_doubt_has_all_done_again() {
    redone_after("nothing else", |_, _| {}, 0);
    redone_after("main moved", |w, _| { std::fs::write(w.root.join("other.txt"), "main\n").unwrap(); git(&w.root, &["add", "-A"]); git(&w.root, &["commit", "-qm", "main moves"]); git(&w.root, &["push", "-q", "origin", "main"]); }, 1);
    redone_after("the check's command", |_, _| set("check.command", json!("true; echo ran >> \"$HOME/checks.log\"")), 2);
    redone_after("the shorter check", |_, _| set("check.again", json!("echo ran >> \"$HOME/checks.log\"")), 2);
    redone_after("a setting of the review", |_, _| set("review.mustFix", json!("minor")), 2);
    redone_after("the review failed", |_, id| put(id, |t| { t.obj_mut("review").put("pass", false); let mut r = t.arr("reviews").to_vec(); r[0]["pass"] = json!(false); t.put("reviews", r); }), 2);
    redone_after("the review gave no verdict", |_, id| put(id, |t| { t.put("reviews", json!([{ "round": 1, "error": "cut off" }])); }), 2);
    redone_after("no record of what was verified", |_, id| put(id, |t| { t.del("verified"); }), 2);
    redone_after("GitHub refused another commit", |w, id| { github(w, &[(12, "")]); put(id, |t| t.obj_mut("prFailure").put("head", "0".repeat(40))) }, 2);
    redone_after("the task's own words", |_, id| put(id, |t| t.put("description", "Do more")), 2);
    redone_after("a program without the guard of the board's folder", |_, _| guard(false), 2);
}

#[test]
fn checks_that_do_not_start_again_are_said_with_the_way_that_works_and_it_goes_on_by_itself() {
    let w = text_world(json!({}));
    let id = refused(&w, "f.txt");
    let t0 = sw::clock::now() - 3600000; sw::clock::set(Some(t0));
    let t = finishes(&w, &id, text());
    assert_eq!(t.s("stage"), "merging", "{}", t.s("msg"));
    sw::clock::advance(RESTART_MS - 1000);
    poll_prs(); assert_eq!(settle(&id).s("stage"), "merging", "not yet");
    sw::clock::advance(2000);
    poll_prs(); let t = settle(&id);
    assert_eq!(t.s("stage"), "approval"); assert!(!t.b("autoMerge") && t.b("mergeIntent"));
    assert!(t.s("msg").contains("did not start again") && t.s("msg").contains("gh pr close 7, then gh pr reopen 7") && t.s("msg").contains("review 1"), "{}", t.s("msg"));
    assert_eq!(row(&id).s("state"), "blocked"); assert!(!merged(&w));
    // reopened: running again is said, then green, and the approved merge goes on
    github(&w, &[(11, "FAILURE"), (12, "")]);
    poll_prs(); let t = settle(&id);
    assert!(t.s("msg").starts_with("Waiting for GitHub checks"), "{}", t.s("msg")); assert!(!merged(&w));
    github(&w, &[(11, "FAILURE"), (12, "SUCCESS")]);
    poll_prs(); let t = settle(&id);
    assert_eq!(t.s("stage"), "done", "{} {}", t.s("msg"), t.at("failure")); kept(&w, &t);
}

#[test]
fn a_risky_task_keeps_its_risk_verdict_on_the_same_commit_only() {
    for same in [true, false] {
        let w = text_world(json!({}));
        std::fs::write(w.root.join(".risk-paths"), "gateway/\n").unwrap(); git(&w.root, &["commit", "-qam", "declared"]); git(&w.root, &["push", "-q", "origin", "main"]);
        let id = refused(&w, "gateway/app.mjs");
        assert_eq!((started(&w, "k"), task(&id).at("risk").s("class")), (1, "risqué"));
        let t = finishes(&w, &id, if same { text() } else { json!({ "files": { "gateway/app.mjs": "v2\n" }, "commit": "v2", "note": "Did v2." }) });
        assert_eq!(t.at("riskReview").s("head"), t.s("prHead"));
        assert!(!merged(&w));
        if same { kept(&w, &t); assert_eq!((started(&w, "k"), t.s("stage")), (1, "merging"), "{}", t.s("msg")); assert!(t.s("msg").contains("risk review"), "{}", t.s("msg")); }
        else { assert_eq!((checked(&w), t.i("reviewRound"), started(&w, "k")), (2, 2, 2), "judged anew: {}", t.s("msg")); }
    }
}

#[test]
fn a_refusal_seen_while_it_waits_for_your_yes_keeps_all_and_asks_you_again_once_green() {
    let w = text_world(json!({}));
    let id = refused(&w, "f.txt");
    let mut s = w.fake.script.borrow().clone(); s["worker"] = json!([text()]); w.script(s);
    poll_prs(); let t = settle(&id);
    kept(&w, &t);
    assert_eq!(t.s("stage"), "approval"); assert!(t.s("msg").starts_with("Waiting for GitHub checks") && t.s("msg").contains("review 1"), "{}", t.s("msg"));
    let told = prompts(&w, t.at("link").s("pane")).len();
    poll_prs(); let t = settle(&id);
    assert_eq!(prompts(&w, t.at("link").s("pane")).len(), told, "the old failure is not told again");
    assert!(finish_line::approve(&id, None, false).is_err(), "red is not green");
    github(&w, &[(11, "FAILURE"), (12, "SUCCESS")]);
    poll_prs(); let t = settle(&id);
    assert!(t.s("msg").starts_with("Approve to merge?") && t.s("msg").contains("Only the pull request's text changed, check and review 1 still stand"), "{}", t.s("msg"));
    assert!(t.at("prFailure").is_null()); assert!(!merged(&w));
}
