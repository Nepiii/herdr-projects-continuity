//! Request GitHub's current PR and job information for the open task without blocking the board.
use super::{Effect, State};
use crate::board::job::Job;
use crate::json::*;

#[derive(Clone, Debug, Default)]
pub struct Ci {
    pub id: String,
    pub pr: String,
    pub asked_at: i64,
    pub request: u64,
    pub waiting: bool,
    pub result: Option<Value>,
}

pub fn request(s: &mut State, fx: &mut Vec<Effect>) {
    if !s.full || s.ctx.web || s.editing.is_some() { return; }
    let Some(r) = s.current().cloned().filter(|r| r.b("pr")) else { return };
    let same = s.ci.id == r.s("id") && s.ci.pr == r.s("pr");
    if same && (s.ci.waiting || s.now.saturating_sub(s.ci.asked_at) < 30_000) { return; }
    let remote = s.remotes.get(r.s("host")).map(|m| (m.machine.clone(), r.t("rid")));
    s.ci = Ci { id: r.t("id"), pr: r.t("pr"), asked_at: s.now, request: s.ci.request + 1, waiting: true, result: if same { s.ci.result.take() } else { None } };
    fx.push(Effect::Run(Job::InspectPr { id: s.ci.id.clone(), pr: s.ci.pr.clone(), remote, request: s.ci.request }));
}

pub fn result(s: &mut State, id: &str, pr: &str, request: u64, result: Value) {
    if s.ci.id == id && s.ci.pr == pr && s.ci.request == request {
        s.ci.waiting = false;
        s.ci.result = Some(result);
    }
}
