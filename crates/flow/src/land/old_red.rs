//! GitHub's failed checks from before the pull request's text was corrected, on a commit that did not change
//! (finish/text_only.rs). They are no new failure and never a pass: the merge waits until GitHub has run them again. The
//! blocker (`prFailure`) keeps which failures they were (`ids`: each check's own run), and since the agent finished
//! again, `keptAt` and `kept` (what stands, for the task's line). When nothing started again after `RESTART_MS`, the
//! task says so, with the way that works. Used by checks.rs and the pull requests' watch (housekeeping/prs.rs).
use super::checks::name;
use crate::clock::now;
use crate::flow::git::pr_number;
use crate::json::*;

/// How long GitHub has to start the checks again: it does so within seconds of the event, or never.
pub const RESTART_MS: i64 = 5 * 60_000;
/// Said to the agent with every failure of GitHub's checks.
pub const TEXT_ONLY: &str = "If only the pull request's title or description is at fault, correct it there (gh pr edit) with no new commit, then finish again: the board keeps its check and its review of this commit. If GitHub starts no check after that, close and reopen the pull request (gh pr close, then gh pr reopen).";

/// One failure, told from the same check failing again: its own job, or its link and its times.
fn id_of(c: &Value) -> String {
    let url = [c.s("detailsUrl"), c.s("targetUrl")].into_iter().find(|s| !s.is_empty()).unwrap_or("");
    if url.contains("/job/") { url.to_string() } else { [&name(c), url, c.s("startedAt"), c.s("completedAt")].join("|") }
}
pub fn ids(failed: &[Value]) -> Vec<String> { let mut v: Vec<String> = failed.iter().map(id_of).collect(); v.sort(); v.dedup(); v }
/// The agent finished again on `head`, where these checks had failed, with nothing changed but the pull request's text.
pub fn kept(t: &Obj, head: &str) -> bool { let f = t.at("prFailure"); f.s("remoteKind") == "checks" && f.b("keptAt") && !head.is_empty() && f.s("head") == head }
/// The failures of before the correction, then those of after it.
pub fn split(t: &Obj, head: &str, failed: Vec<Value>) -> (Vec<Value>, Vec<Value>) {
    if !kept(t, head) { return (vec![], failed); }
    let known = strings(t.at("prFailure").at("ids"));
    failed.into_iter().partition(|c| known.contains(&id_of(c)))
}
/// GitHub had its time to start them again.
pub fn over(t: &Obj, head: &str) -> bool { kept(t, head) && now() - t.at("prFailure").i("keptAt") >= RESTART_MS }
/// The task's line while it waits: `msg`, and what was kept and why.
pub fn line(t: &Obj, head: &str, msg: String) -> String { if kept(t, head) { format!("{msg} · {}", t.at("prFailure").s("kept")) } else { msg } }
/// The way that starts the checks again on the same commit.
fn way(pr: &str) -> String { let n = pr_number(pr); format!("Close and reopen the pull request, on the same commit: gh pr close {n}, then gh pr reopen {n}. gh run rerun may read the old text again; a new commit has everything checked and reviewed again.") }
/// Nothing started again: the task says it, and what to do. The blocker and a merge you approved stay, so it goes on by
/// itself once the checks are green.
pub fn not_restarted(t: &mut Obj, old: &[Value]) {
    let (head, way) = (t.at("prFailure").t("head"), way(t.s("pr")));
    let names = super::checks::unique(old.iter().map(name)).join(", ");
    let msg = line(t, &head, format!("GitHub's checks did not start again after the pull request's text was corrected: {names}. {way} It goes on by itself once they pass"));
    t.obj_mut("prFailure").put("next", way);
    t.put("stage", "approval"); t.put("msg", msg);
    t.put("checksWait", Value::Null); t.put("autoMerge", false); t.put("autoMergeLocal", false);
}
