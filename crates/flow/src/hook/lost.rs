//! A runner lost before it finished its step: its marker's process is dead, or a step that was asked for (a start, a
//! check, a merge) never got a runner at all (the command that asked was ended with everything it started, before the
//! runner took the task: a systemd oneshot ends its whole cgroup, #312). The step is tried again once; the second time the task fails, with
//! what happened and how to start it again. A review whose reviewer shows a dialog ("reviewneeds") waits for the human,
//! but its runner is what sees the answer: without one it is lost like any other. Looked at for every task in a runner's stage, with a pane or not yet.
use super::reconcile::upd;
use crate::board::keys::key_name;
use crate::clock::now;
use crate::json::*;
use crate::runner::spawn_runner;
use crate::store::{failures::failure_patch, files::{dir_of, marker_alive, RUNNER_STAGES}, runner_log, tasks::{update_wait, Change, Task}};

/// How long a step may wait for its runner to take the task.
pub const GRACE_MS: i64 = 30000;
/// The stages a start's runner stands in (delegate/jobs.rs).
const START: [&str; 2] = ["starting", "setup"];
/// When its runner was last asked for: put in the queue, taken from it, moved to its stage, or tried again.
fn asked_at(t: &Task) -> i64 { [t.i("runnerAsked"), t.i("at"), t.i("queuedAt"), t.i("since")].into_iter().max().unwrap_or(0) }
/// The stage a start is asked for again in, and when.
pub fn ask_start(t: &mut Task) { t.put("stage", "starting"); t.put("runnerAsked", now()); }
/// A review stopped twice: the title of its failure, which `retry` knows it by (actions/review_lost.rs).
pub const REVIEW_LOST: &str = "The review stopped twice without a verdict";
/// The steps only a runner takes further. "reviewneeds" is not one of RUNNER_STAGES: those show as at work (state.rs).
fn stands(stage: &str) -> bool { RUNNER_STAGES.contains(&stage) || stage == "reviewneeds" }
/// A runner's stage with no runner is waiting for nothing, but a merge that waits its turn in the line (finish/line.rs)
/// or for GitHub's automatic merge (finish/auto_merge.rs): those have none until their turn.
pub fn needs_runner(t: &Task) -> bool { stands(t.s("stage")) && !t.b("autoMerge") && !crate::finish::line::in_line(t) }
fn lost(t: &Task) -> bool {
    if t.at("runner").is_object() { return !marker_alive(t.at("runner")); }
    needs_runner(t) && now() - asked_at(t) > GRACE_MS
}
/// A lost runner's marker is cleared and its step tried again once; the next time the task fails. Returns whether
/// it was lost (the caller then leaves the task alone for this pass).
pub fn retry_lost(t: &Task) -> bool {
    if !lost(t) { return false; }
    let id = t.s("id");
    let mut was = false;
    let Ok(cur) = update_wait(id, 10000, |t| {
        if !lost(t) { return Ok(Change::Keep); }
        was = true;
        t.put("runner", Value::Null); let r = t.i("retried") + 1; t.put("retried", r);
        Ok(Change::Write)
    }) else { return false };
    if !was { return false; }
    let stage = cur.t("stage");
    let auto = stage == "merging" && cur.b("autoMerge"); // a remembered auto-merge runs nothing
    if cur.b("runner") || !stands(&stage) || auto { return true; }
    let job = if stage == "merging" { "land" } else if START.contains(&stage.as_str()) { "delegate" } else if stage == "reviewing" && cur.b("comparing") { "compare" } else { "pipeline" };
    let review = ["reviewing", "reviewneeds"].contains(&stage.as_str()) && job == "pipeline";
    let how = if t.at("runner").is_object() { "its runner died" } else { "it had no runner" };
    if cur.i("retried") <= 1 {
        runner_log::note(id, &format!("step lost ({stage}): {how}, tried again once"));
        upd(id, |t| { if job == "delegate" { ask_start(t); } else { t.put("runnerAsked", now()); } if job == "pipeline" { t.put("stage", "checking"); } true });
        spawn_runner(job, id, &[]);
        return true;
    }
    runner_log::note(id, &format!("step lost ({stage}): {how}, for the second time: the task fails"));
    let f = if job == "delegate" { cut_start() } else if review { cut_review(id) } else {
        json!({ "stage": "workflow", "title": "A workflow step stopped unexpectedly", "detail": format!("The {} step ended without finishing, twice.", if t.at("runner").b("job") { t.at("runner").t("job") } else { job.to_string() }), "next": "Reply to the agent or delegate again to retry.", "auth": false })
    };
    let msg = if job == "delegate" { "Could not start: its start was cut off, twice".to_string() } else { f.t("title") };
    upd(id, |t| {
        t.put("stage", "failed"); t.put("msg", msg); t.put("retried", 0); // started again, by you or its agent, it has its one retry
        for (k, v) in failure_patch(&obj(f)) { t.insert(k, v); }
        true
    });
    true
}
/// The failure of a review that stopped twice: where its reasons are, and how to have it reviewed.
fn cut_review(id: &str) -> Value {
    json!({ "stage": "workflow", "title": REVIEW_LOST, "agentCanFix": false, "auth": false,
        "detail": format!("The review was started again once, and stopped again without a verdict. Why, each time, is in {}.", dir_of(id).join("runner.log").display()),
        "next": format!("Review it again: {}, or herdr-projects retry {id}. Nothing is sent to its agent.", key_name("yes")) })
}
/// The failure of a start that was cut off twice: what happened, in plain words, and how to start it again.
fn cut_start() -> Value {
    json!({ "stage": "start", "title": "The start was cut off", "agentCanFix": false, "auth": false,
        "detail": "The job that starts this task (its worktree, its space and its agent) ended before it was done, twice, with nothing said: it was ended from outside. Most often that is the command that delegated the task, run from a script or a service that ends everything it started when it ends itself (a systemd oneshot).",
        "next": format!("Delegate again ({}). From a script or a service: while herdr runs on this machine, its keeper does, and the start is handed to it, so it no longer ends with the command.", key_name("delegate")) })
}
