//! A failed GitHub Actions run that a later run of the same workflow took the place of, on the same commit. GitHub keeps
//! both in a pull request's checks: once its description is corrected, the run that refused the old text stays listed as
//! failed beside the one that passed. A later run is one of the same workflow file, for the same event, branch and pull
//! requests. Each failed job is then judged by the job of that name in the later run: passed, failed or still running.
//! Skipped there, or not in it, the failure stands, and so it does where GitHub does not say (readable.rs, expected.rs).
use super::checks::{name, word};
use super::readable::{self, Run};
use crate::flow::git::{CHECK_BAD, CHECK_GOOD};
use crate::json::*;
use std::path::Path;

/// The newest run that took the place of `r`; None when there is none, or when GitHub did not say what tells them apart.
pub fn later<'a>(runs: &'a [Run], r: &Run) -> Option<&'a Run> {
    if r.event.is_empty() || r.branch.is_empty() { return None; }
    let same = |x: &Run| x.path == r.path && x.event == r.event && x.branch == r.branch && x.prs == r.prs;
    runs.iter().filter(|x| same(x) && x.number > r.number && r.number > 0).max_by_key(|x| x.number)
}
pub fn failed(r: &Run) -> bool { r.status.eq_ignore_ascii_case("completed") && CHECK_BAD.contains(&r.conclusion.to_uppercase().as_str()) }
fn bad(c: &Value) -> bool { CHECK_BAD.contains(&word(c).as_str()) }
/// The checks with each failure of a run that a later one replaced judged by that later run.
pub fn judged(checks: &[Value], runs: &[Run]) -> Vec<Value> {
    checks.iter().filter_map(|c| {
        let keep = Some(c.clone());
        let Some(id) = readable::run_of(c).filter(|_| bad(c)) else { return keep };
        let Some(new) = runs.iter().find(|r| r.id == id).and_then(|r| later(runs, r)) else { return keep };
        let there: Vec<&Value> = checks.iter().filter(|o| o.b("run") == c.b("run") && name(o) == name(c) && readable::run_of(o).as_deref() == Some(new.id.as_str())).collect();
        // Listed there, and really run (or still running): that one is in the list by itself.
        if !there.is_empty() { return if there.iter().any(|o| matches!(word(o).as_str(), "SKIPPED" | "NEUTRAL")) { keep } else { None }; }
        // Not listed yet, in a run not through: still to come.
        if !new.status.eq_ignore_ascii_case("completed") { let mut p = c.clone(); p["status"] = json!("QUEUED"); p["conclusion"] = json!(""); p["detailsUrl"] = json!(new.url); return Some(p); }
        keep
    }).collect()
}
/// GitHub's list for the commit `head`, judged; the commit's runs are only asked for when one of its jobs failed.
pub fn of_list(root: &Path, head: &str, checks: Vec<Value>) -> Vec<Value> {
    if head.is_empty() || !checks.iter().any(|c| bad(c) && readable::run_of(c).is_some()) { return checks; }
    match readable::runs(root, head) { Ok(runs) => judged(&checks, &runs), Err(_) => checks }
}
/// The runs of one workflow without the failed ones that a later run replaced.
pub fn standing<'a>(all: &[Run], mine: &[&'a Run]) -> Vec<&'a Run> { mine.iter().filter(|r| !(failed(r) && later(all, r).is_some())).copied().collect() }
/// Neither failed nor still to come.
pub fn through(r: &Run) -> bool { r.status.eq_ignore_ascii_case("completed") && CHECK_GOOD.contains(&r.conclusion.to_uppercase().as_str()) }
