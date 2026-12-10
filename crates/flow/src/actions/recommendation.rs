//! Answer a newly filed reversible question when the task's diff will be reviewed.
use super::{blocked, filing::Report};
use crate::err::Res;
use crate::flow::{git, ready};
use crate::json::*;
use crate::store::measures::{journal, requests};
use crate::store::motifs::REVERSIBLE;
use crate::store::repos::git_out;
use crate::store::reviews::recommendations;
use crate::store::tasks::Task;
use std::path::Path;

pub(super) fn answer(t: &mut Task, r: &Report) -> Res<bool> {
    let Some(question) = &r.question else { return Ok(false) };
    let motif = r.motif.as_deref().unwrap_or_default();
    if r.own != "agent" || t.s("stage") != "working" || t.b("attemptOf") || !crate::flow::task::is_agent_task(t)
        || !["", "question", "permission"].contains(&r.kind.as_str()) || !REVERSIBLE.contains(&motif)
        || !blocked::valid_suggestion(&r.suggest) || crate::research::is_research(t) || crate::chat_only::is_chat(t)
        || crate::plan::pending(t) || !crate::finish::auto_merge::reviewed(t) || !git::change_of(t).is_some_and(|c| c.b("stat")) {
        return Ok(false);
    }
    let tree = Path::new(t.s("worktree"));
    if t.s("branch").is_empty() || !git_out(tree, &["symbolic-ref", "--short", "HEAD"]).is_ok_and(|branch| branch == t.s("branch")) {
        return Ok(false);
    }
    // Tasks adopted by an older board did not have an execution id yet.
    if t.b("as") && !t.b("attemptExecution") {
        t.put("attemptExecution", crate::store::attempts::next_execution()?);
    }
    let at = crate::clock::now();
    let version = ready::next_report(t);
    let kind = if r.kind == "permission" { "permission" } else { "question" };
    let mut decision = question.saved(r, &json!(r.msg), at, version);
    decision["kind"] = json!(kind);
    decision["suggestion"] = json!(r.suggest);
    let event = requests::automatic_answer(t, &decision);
    journal::queue(t, Some(event));
    let mut choices = t.arr(recommendations::DECISIONS).to_vec();
    choices.push(decision);
    t.put(recommendations::DECISIONS, choices);
    ready::cancel(t);
    t.del("etaWake");
    t.put("turnOpen", true);
    Ok(true)
}
