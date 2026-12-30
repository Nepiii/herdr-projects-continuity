//! Only the pull request's text changed: GitHub's checks had refused its description, the agent corrected it and
//! finished again on the same commit. The check and the review that passed there are kept, and with them the verdicts of
//! the risk review and of the QA (both are of one commit already): nothing runs again, and the merge waits for GitHub's
//! checks (land/old_red.rs). What was verified is `verified` on the task: the commit, what its check proved
//! (land/same_content.rs), the settings it all ran with and the review's round. It is in the board's own record, which
//! the guard refuses to the agent (agents/board_guard.rs); an agent whose program has no such guard has nothing kept, and
//! the content is read again from git, with main just fetched. Any doubt, and all is done again.
use crate::clock::now;
use crate::json::*;
use crate::land::{checks, old_red, same_content::{self, Proof}};
use crate::store::reviews::{passed_review, recommendations::{matches_draft, DECISIONS}};
use crate::store::settings::lookup::work;
use crate::store::tasks::Task;
use crate::sync::Synced;
use std::path::Path;

pub const KEY: &str = "verified";
/// What a check that passed in this round proved, and the settings it ran with.
pub struct Checked { pub proof: Proof, pub of: String }

/// Everything besides the files that the check, the review, the risk review and the QA depend on, as one fingerprint.
pub fn settings_of(t: &Obj) -> String {
    let ch = work(Some(t));
    let mut all: Vec<String> = ch.iter().filter(|(k, _)| ["check.", "review.", "reviewer.", "qa.", "workspace.setup"].iter().any(|p| k.starts_with(p))).map(|(k, v)| format!("{k}={v}")).collect();
    all.sort();
    all.extend(["title", "description", "taskPlan", "plan", DECISIONS].iter().map(|k| format!("{k}={}", t.at(k))));
    crate::task_plan::fingerprint(&all.join("\n"))
}
/// The review passed at `head`, whose check passed in this same round: kept on the task for a later one.
pub fn note(t: &mut Task, c: &Checked, head: &str) {
    let round = crate::store::reviews::review_history(t).last().map(|e| e.i("round")).unwrap_or(0);
    if settings_of(t) != c.of { return; } // changed while it was checked or reviewed
    t.put(KEY, json!({ "head": head, "tree": c.proof.tree, "main": c.proof.main, "with": c.proof.with, "of": c.of, "round": round }));
}
fn guarded(t: &Obj) -> bool { let a = t.s("agent"); crate::agents::adapter::has_guards(a) && crate::agents::installed::hook_usable(a) }
/// The review that stands, when nothing but the pull request's text can have changed since GitHub's checks failed.
pub fn stands(t: &Task, check: &str, tree: &str, synced: Option<&Synced>) -> Option<Value> {
    let (v, f) = (t.at(KEY), t.at("prFailure"));
    let head = v.s("head");
    if head.is_empty() || f.s("remoteKind") != "checks" || f.s("head") != head || t.s("prHead") != head || strings(f.at("ids")).is_empty() { return None; }
    if check.is_empty() || tree.is_empty() || !checks::looked_at(t) || !guarded(t) { return None; }
    if t.b("proposition") || t.b("setupPending") || t.b("attemptOf") || t.at("mergeIntent").b("anyway") { return None; }
    // Its risks were found not handled on this commit: a review that failed.
    let risk = t.at(super::risk_review::KEY);
    if risk.s("head") == head && risk.at("meets") == &json!(false) { return None; }
    // The same files, nothing uncommitted, on the same main, with the same command.
    let now = synced.filter(|r| r.status == "current").and_then(|r| same_content::passed(Path::new(tree), head, check, Some(r)))?;
    if now != (Proof { tree: v.t("tree"), main: v.t("main"), with: v.t("with") }) || settings_of(t) != v.s("of") { return None; }
    let (review, _, round) = passed_review(t)?;
    (round == v.i("round") && matches_draft(t, &review)).then_some(review)
}
/// The round goes on with all of it kept: the failures there are now are of before the correction, and one after it is news.
pub fn keep(t: &mut Task) {
    let head = t.at(KEY).t("head");
    let mut what = vec!["check".to_string(), format!("review {}", t.at(KEY).i("round"))];
    for (k, name) in [(super::risk_review::KEY, "risk review"), (super::qa::KEY, "QA")] { if t.at(k).s("head") == head && !t.at(k).b("error") { what.push(name.into()); } }
    let words = format!("{} kept: same commit, main and settings, only the pull request's text changed", what.join(", "));
    let f = t.obj_mut("prFailure"); f.put("keptAt", now()); f.put("kept", words);
    t.put("prSeen", ""); t.put("prState", "waiting");
}
/// Everything is done again: nothing of an earlier round stands.
pub fn drop(t: &mut Task) {
    t.del(KEY);
    if t.at("prFailure").is_object() { let f = t.obj_mut("prFailure"); f.del("keptAt"); f.del("kept"); }
}
/// The line of a task that waits for your yes meanwhile.
pub fn waiting_line(t: &Obj) -> Option<String> { let h = t.t("prHead"); old_red::kept(t, &h).then(|| old_red::line(t, &h, "Waiting for GitHub checks".into())) }
