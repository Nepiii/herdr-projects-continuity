//! What runs on a task without its agent, for herdr's sidebar: the `activity` token on the task's pane, with when it
//! began (`activity_since`), and the detail row 2 carries after where it stands: the check's count and time, the GitHub
//! checks still running, the task a merge waits for, or why it waits for you. Every word is the board's own record of
//! the task. The tokens' contract, for a sidebar plugin that draws them (herdr-radar): docs/sidebar.md.
use crate::json::*;
use crate::land::checks::unique;
use crate::shown::states::{group_of, qa_running, under_review};

/// The values of `activity`, one per kind of work under way without the task's agent. Empty: nothing runs, or the task
/// waits for you.
pub mod activity {
    /// The board runs the repo's check, or waits for its turn to.
    pub const CHECK: &str = "check";
    /// The same, once the check's count names tests: a check turns from `check` to `tests` at its first count.
    pub const TESTS: &str = "tests";
    pub const REVIEW: &str = "review";
    pub const QA: &str = "qa";
    /// The merge waits for GitHub's checks on the pull request.
    pub const CI: &str = "ci";
    /// The board pushes or merges, or waits for its turn to merge.
    pub const MERGE: &str = "merge";
    /// The board sets up the worktree (`workspace.setup`, a script) or starts the agent.
    pub const SETUP: &str = "setup";
}
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Stage { pub activity: &'static str, pub since: i64, pub detail: String }
fn on(activity: &'static str, since: i64, detail: String) -> Stage { Stage { activity, since, detail } }
/// The first stamp that is there: a stamp of the step itself, else when the row's time began.
fn first(stamps: &[i64]) -> i64 { stamps.iter().copied().find(|s| *s > 0).unwrap_or(0) }
fn mins(ms: i64) -> String { if ms < 60000 { "<1m".into() } else { format!("{}m", ms / 60000) } }
fn line(s: &str) -> String { crate::text::squash(&crate::store::failures::strip_ansi(s)) }
/// The board's own check: `31/47 tests · 2m/5m` (its count, its time so far and a full run's usual time).
pub fn check_detail(c: &Value, now: i64) -> String {
    match c.s("state") {
        "known" => return "already passed for this code".into(),
        "waiting" => return format!("waiting for its turn{}", if c.i("ahead") > 0 { format!(" · {} ahead", c.i("ahead")) } else { String::new() }),
        _ => {}
    }
    let spent = (now - if c.b("runAt") { c.i("runAt") } else { c.i("at") }).max(0);
    let time = if c.i("usual") > 0 { format!("{}/{}", mins(spent), mins(c.i("usual")).trim_start_matches('<')) } else { mins(spent) };
    if c.i("total") > 0 { format!("{}/{}{} · {time}", c.i("done").min(c.i("total")), c.i("total"), if c.b("unit") { format!(" {}", c.s("unit")) } else { String::new() }) } else { time }
}
/// GitHub's checks the merge waits for, by name: `build, test` (the row's time, last, says for how long).
fn ci_detail(r: &Obj) -> String {
    let w = r.at("checksWait");
    let names = unique(strings(w.at("names")).into_iter().chain(strings(w.at("flows"))));
    if names.is_empty() { "not started".to_string() } else { names.join(", ") }
}
/// `r`: the task as its row reads it (shown/states.rs: as_row).
pub fn stage_of(r: &Obj, now: i64) -> Stage {
    if r.b("archivedAt") { return Stage::default(); }
    let at = r.i("at");
    // A turn cut off by a provider error, waiting to be tried again: its agent's, and its line counts down.
    if crate::store::retries::waiting_of(r).is_some() { return Stage::default(); }
    if r.s("state") == "working" {
        if under_review(r) { return on(if qa_running(r) { activity::QA } else { activity::REVIEW }, first(&[r.i("reviewAt"), at]), String::new()); }
        let c = r.at("check");
        match r.s("stage") {
            "checking" if c.is_object() => { let tests = c.i("total") > 0 && c.s("unit").to_lowercase().contains("test"); return on(if tests { activity::TESTS } else { activity::CHECK }, first(&[c.i("at"), at]), check_detail(c, now)); }
            "checking" => return on(activity::CHECK, at, String::new()),
            "merging" if r.b("autoMerge") && r.b("checksWait") => return on(activity::CI, first(&[r.at("checksWait").i("since"), at]), ci_detail(r)),
            "merging" if r.b("lineAt") && !r.b("lineTurn") => return on(activity::MERGE, first(&[r.i("lineAt"), at]), line(r.s("msg").trim_start_matches("Waiting to merge: "))),
            "pushing" | "merging" => return on(activity::MERGE, at, String::new()),
            "starting" | "setup" => return on(activity::SETUP, at, String::new()),
            _ => {}
        }
        return Stage::default();
    }
    // It waits for you, or went wrong: why, in one line, and no activity.
    if group_of(r) == "needs you" || r.s("state") == "error" {
        let why = if crate::shown::states::failed_review(r) { crate::status_words::review_tally(r) } else if r.at("failure").b("title") { r.at("failure").t("title") } else if r.b("plain") { String::new() } else { r.t("msg") };
        // Never the standing words again (`needs you · Needs you`).
        let why = line(&why);
        let said = crate::shown::states::who_stands(r).1;
        return Stage { detail: if why.eq_ignore_ascii_case(&said) { String::new() } else { why }, ..Default::default() };
    }
    Stage::default()
}
