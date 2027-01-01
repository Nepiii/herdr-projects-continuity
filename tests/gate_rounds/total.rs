//! The cap on automatic rounds across every reason (`review.total`): mixed reasons reach it, a reply does not start
//! it again, a merge anyway does; and after a review that passed, the next one reads only what changed since.
use crate::common;
use common::*;
use serde_json::{json, Value};
use sw::json::*;
use sw::store::reviews::review_history;

pub(super) fn major(subject: &str) -> Value { json!({ "verdict": { "meets": true, "text": "Looked at it.", "findings": [{ "severity": "major", "subject": subject, "where": "f.txt", "proof": { "ran": "ran it", "saw": "it is wrong" } }] } }) }
pub(super) fn still(id: &str, subject: &str) -> Value { let mut v = major(subject); v["verdict"]["findings"][0]["id"] = json!(id); v }
pub(super) fn pass() -> Value { json!({ "verdict": { "meets": true, "text": "Looked at it.", "findings": [] } }) }
pub(super) fn work(n: i64, good: bool) -> Value {
    let mut files = json!({ "f.txt": format!("{n}\n") });
    if good { files["good.txt"] = json!("ok\n"); }
    json!({ "files": files, "commit": format!("v{n}"), "note": format!("Did v{n}.") })
}
pub(super) fn settled(id: &str, want: &str) -> Obj { let mut t = settle(id); for _ in 0..4 { if t.s("stage") != want { t = settle(id); } } t }
fn git(tree: &std::path::Path, args: &[&str]) -> String {
    let o = std::process::Command::new("git").args(["-c", "user.name=t", "-c", "user.email=t@t"]).args(args).current_dir(tree).output().unwrap();
    assert!(o.status.success(), "git {args:?}: {}", String::from_utf8_lossy(&o.stderr));
    String::from_utf8_lossy(&o.stdout).trim().to_string()
}

#[test]
fn a_failed_check_and_failed_reviews_together_stop_at_review_total_and_a_reply_does_not_start_the_count_again() {
    let w = world_with(Opts { repo: true, settings: json!({ "review.rounds": 3, "review.total": 2 }), repo_settings: Some(json!({ "check.command": "test -f good.txt" })), ..Default::default() });
    w.script(json!({ "worker": [work(1, false), work(2, true), work(3, true)], "reviewer": [major("Wrong number"), still("F1", "Still the wrong number")] }));
    let id = w.add("Mixed reasons");
    delegate(&id);
    let t = settled(&id, "approval");
    assert_eq!(t.s("stage"), "approval", "{}", t.at("failure"));
    // the check went back once, the review once: the third round waits for you, though each reason had rounds left
    assert_eq!((t.i("checkFails"), t.i("reviewRounds"), sw::finish::rounds::spent(&t)), (1, 1, 2));
    assert_eq!(prompts(&w, t.at("link").s("pane")).len(), 3);
    assert!(t.s("msg").starts_with("2 automatic rounds reached: 1 failed check, 1 review (review.total). Approve to merge? Review: Fail · 1 major."), "{}", t.s("msg"));
    // your reply sets the per-reason counters to 0, not this one: a failed review after it waits for you at once
    w.script(json!({ "worker": [work(4, true)], "reviewer": [major("Wrong again")] }));
    sw::actions::talk::tell(&id, "Try once more.", false).unwrap();
    let t = settled(&id, "approval");
    assert_eq!(t.s("stage"), "approval", "{}", t.at("failure"));
    assert_eq!((prompts(&w, t.at("link").s("pane")).len(), sw::finish::rounds::spent(&t)), (4, 2), "nothing went back by itself");
    assert!(t.s("msg").starts_with("2 automatic rounds reached"), "{}", t.s("msg"));
    // merging it all the same is you starting it again: the count goes
    sw::actions::finish_line::approve(&id, None, true).unwrap();
    assert_eq!(sw::finish::rounds::spent(&task(&id)), 0);
}

#[test]
fn a_new_delegation_starts_the_count_again_and_review_total_0_sends_nothing_back() {
    let w = world_with(Opts { repo: true, settings: json!({ "review.total": 0 }), ..Default::default() });
    w.script(json!({ "worker": [work(1, false)], "reviewer": [major("Wrong number")] }));
    let id = w.add("Nothing by itself");
    delegate(&id);
    let t = settled(&id, "approval");
    assert_eq!((t.s("stage"), prompts(&w, t.at("link").s("pane")).len(), t.i("reviewRounds")), ("approval", 1, 0));
    assert!(t.s("msg").starts_with("review.total is 0: nothing goes back by itself"), "{}", t.s("msg"));
    sw::store::tasks::update(&id, |t| { t.put("autoRounds", json!({ "n": 5, "why": ["review"] })); Ok(sw::store::tasks::Change::Write) }).unwrap();
    delegate(&id);
    assert_eq!(sw::finish::rounds::spent(&task(&id)), 0);
}

#[test]
fn after_a_review_that_passed_the_next_reads_only_what_changed_since_and_a_merge_in_between_brings_back_the_whole_change() {
    let w = world();
    w.script(json!({ "worker": [work(1, false)], "reviewer": [pass()] }));
    let id = w.add("Delta");
    delegate(&id);
    let t = settled(&id, "approval");
    assert_eq!(t.s("stage"), "approval", "{}", t.at("failure"));
    let first = review_history(&t).last().unwrap().t("head");
    let tree = std::path::PathBuf::from(t.s("worktree"));
    let since = |head: &str| sw::finish::review_since::since_of(&t, head);
    assert_eq!(since(&first), None, "nothing changed since");
    // a commit on top: only it is read
    std::fs::write(tree.join("f.txt"), "2\n").unwrap();
    git(&tree, &["commit", "-qam", "v2"]);
    let second = git(&tree, &["rev-parse", "HEAD"]);
    assert_eq!(since(&second).as_deref(), Some(first.as_str()));
    let ch = sw::store::settings::lookup::work(Some(&t));
    let change = json!({ "head": second, "range": "a...HEAD", "stat": "1 file changed" });
    let brief = sw::finish::review_brief::review_brief(&t, &sw::finish::review_brief::Brief { text: "Did v2.", change: Some(&change), to_land: true, ch: &ch, earlier: None, check: "", since: Some(&first) }).unwrap();
    assert!(brief.contains(&format!("`git diff a...HEAD`. Its review passed on commit {first}; since then only this changed, and that is what you review now: `git diff {first}..HEAD`.")), "{brief}");
    // a merge since the review that passed (main merged in): the whole change, as before
    git(&tree, &["checkout", "-q", "-b", "side", &first]);
    std::fs::write(tree.join("side.txt"), "side\n").unwrap();
    git(&tree, &["add", "side.txt"]); git(&tree, &["commit", "-qm", "side"]);
    git(&tree, &["checkout", "-q", t.s("branch")]);
    git(&tree, &["merge", "-q", "--no-ff", "-m", "merge side", "side"]);
    assert_eq!(since(&git(&tree, &["rev-parse", "HEAD"])), None, "a merge in between");
    // a review that failed last: the whole change too
    let mut failed = t.clone();
    let mut hist = review_history(&t); hist.last_mut().unwrap()["pass"] = json!(false); failed.put("reviews", hist);
    assert_eq!(sw::finish::review_since::since_of(&failed, &second), None);
}

#[test]
fn a_review_after_pull_request_feedback_keeps_the_earlier_findings() {
    let w = world();
    let minor = json!({ "verdict": { "meets": true, "text": "Fine.", "findings": [{ "severity": "minor", "subject": "A name is unclear", "where": "f.txt", "proof": { "ran": "read it", "saw": "it is wrong" } }] } });
    w.script(json!({ "worker": [work(1, false)], "reviewer": [minor] }));
    let id = w.add("Feedback");
    delegate(&id);
    let t = settled(&id, "approval");
    assert_eq!(t.s("stage"), "approval", "{}", t.at("failure"));
    // the pull request's feedback went back (prs.rs keeps prRounds through the reply that sends it): the next review is
    // a later round on the earlier findings, so a new major finding is left out and the work passes
    w.script(json!({ "worker": [work(2, false)], "reviewer": [major("A brand new worry")] }));
    sw::actions::talk::tell(&id, "Pull request feedback: rename it.", false).unwrap();
    sw::store::tasks::update(&id, |t| { t.put("prRounds", 1); Ok(sw::store::tasks::Change::Write) }).unwrap();
    let t = settled(&id, "approval");
    assert_eq!(t.s("stage"), "approval", "{}", t.at("failure"));
    assert_eq!(t.at("review").at("pass"), &json!(true), "{}", t.at("review"));
    assert!(t.at("review").arr("findings").is_empty(), "{}", t.at("review"));
}

#[test]
fn an_autopilot_delegation_or_retry_does_not_start_the_count_again_yours_does() {
    use common::pilot::*;
    let w = pilot_world();
    let co = proj(&w);
    w.script(json!({ "coordinator": [{ "status": "working" }, { "status": "working" }, { "status": "working" }] }));
    ok(&["autopilot", "on", "--project", "proj", "--goal", "Docs", "--autopilot.every", "none", "--autopilot.startAtOnce", "no"]);
    tick(&w);
    in_pane(&w, &pane_of(&co));
    assert!(sw::autopilot::turn::autopilot_turn(&co));
    ok(&["add", "Mine", "--repo", "proj"]);
    let id = sw::store::tasks::list(Default::default()).into_iter().find(|t| t.s("title") == "Mine").unwrap().t("id");
    let spent = json!({ "n": 6, "why": ["review"] });
    sw::store::tasks::update(&id, |t| { t.put("autoRounds", spent.clone()); Ok(sw::store::tasks::Change::Write) }).unwrap();
    ok(&["delegate", &id]);
    assert_eq!(sw::finish::rounds::spent(&task(&id)), 6, "the autopilot's delegation is not you");
    settle(&id);
    let failed = || sw::store::tasks::reopen(&id, |t| { t.put("stage", "failed"); t.put("failure", json!({ "stage": "check", "title": "The check failed", "detail": "boom" })); Ok(sw::store::tasks::Change::Write) }).unwrap();
    failed();
    sw::actions::finish_line::retry(&id).unwrap();
    assert_eq!(sw::finish::rounds::spent(&task(&id)), 6, "nor a retry in its turn");
    sw::runner::drain_jobs(&|_, _, _| {});
    // your own shell: it starts again
    in_pane(&w, "");
    failed();
    sw::actions::finish_line::retry(&id).unwrap();
    assert_eq!(sw::finish::rounds::spent(&task(&id)), 0);
}

#[test]
fn a_retry_from_the_tasks_own_agent_does_not_start_the_count_again() {
    use common::pilot::in_pane;
    let w = world();
    w.script(json!({ "worker": [work(1, false)], "reviewer": [pass()] }));
    let id = w.add("Its own");
    delegate(&id);
    let t = settled(&id, "approval");
    assert_eq!(t.s("stage"), "approval", "{}", t.at("failure"));
    let failed = || sw::store::tasks::set(&id, json!({ "stage": "failed", "autoRounds": { "n": 6, "why": ["review"] }, "failure": { "stage": "check", "title": "The check failed", "detail": "boom" } })).unwrap();
    failed();
    in_pane(&w, t.at("link").s("pane"));
    sw::actions::finish_line::retry(&id).unwrap();
    assert_eq!(sw::finish::rounds::spent(&task(&id)), 6, "the agent's own retry is not you");
    in_pane(&w, "");
}

#[test]
fn the_fallbacks_turn_counts_in_review_total() {
    let w = cut_world("30", json!({ "worker.fallback": "codex", "review.rounds": 1, "review.total": 3 }));
    w.script(json!({ "worker": [work(1, false), work(2, false), work(3, false), work(4, false)], "reviewer": [major("Wrong number"), still("F1", "Still wrong"), major("Wrong again"), still("F2", "Wrong still")] }));
    let id = w.add("Fallback counts");
    delegate(&id);
    let t = settled(&id, "approval");
    assert_eq!(t.s("stage"), "approval", "{}", t.at("failure"));
    assert_eq!(starts(&w), vec!["claude", "codex"]);
    // one review round back, the fallback's turn, one round of its own: then it waits for you
    assert_eq!(sw::finish::rounds::spent(&t), 3);
    assert!(t.s("msg").starts_with("3 automatic rounds reached: 2 review, 1 fallback agent (review.total)."), "{}", t.s("msg"));
    assert_eq!(review_history(&t).len(), 4);
}

#[test]
fn an_approved_merge_repair_at_review_total_says_why_it_waits() {
    let w = world_with(Opts { repo: true, settings: json!({ "review.total": 1 }), ..Default::default() });
    w.script(json!({ "worker": [work(1, false)], "reviewer": [pass()] }));
    let id = w.add("Approved repair");
    delegate(&id);
    let t = settled(&id, "approval");
    assert_eq!(t.s("stage"), "approval", "{}", t.at("failure"));
    // the approved merge is being repaired (as after a conflict), its one automatic round spent: the repair fails review
    w.script(json!({ "worker": [work(2, false)], "reviewer": [major("The repair broke it")] }));
    sw::store::tasks::update(&id, |t| { t.put("autoRounds", json!({ "n": 1, "why": ["conflict"] })); Ok(sw::store::tasks::Change::Write) }).unwrap();
    sw::flow::send::send_own(&id, "Repair it.", "conflict", true, obj(json!({ "mergeIntent": { "approvedAt": 1, "repairs": 1 } })), 0).unwrap();
    let t = settled(&id, "failed");
    assert_eq!(t.s("stage"), "failed", "{}", t.s("msg"));
    assert!(t.s("msg").starts_with("1 automatic round reached: 1 conflict with main (review.total). Approved merge repair is not ready"), "{}", t.s("msg"));
    assert!(t.at("failure").s("detail").starts_with("1 automatic round reached"), "{}", t.at("failure"));
}
