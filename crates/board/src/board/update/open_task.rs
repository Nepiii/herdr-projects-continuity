//! Opening a task's full page or bringing its own Herdr conversation forward.
use super::{actions::attempt_now, Effect};
use crate::board::{job::Job, keys::key_name, state::State};
use crate::json::*;
use crate::shown::{ink::Ink, words::clean};

/// The task's openable agent, including an asleep agent or the selected attempt.
fn agent_target(s: &State, r: &Obj) -> Option<Obj> {
    if crate::flow::task::is_agent_task(r) { return Some(r.clone()); }
    attempt_now(s, r).filter(crate::flow::task::is_agent_task)
}
pub fn can_open_agent(s: &State, r: &Obj) -> bool {
    !r.b("archivedAt") && if r.b("host") { r.at("link").b("pane") } else { crate::flow::task::is_agent_task(r) || attempt_now(s, r).is_some_and(|c| crate::flow::task::is_agent_task(&c)) }
}
/// Into the selected task's agent: its real herdr pane (attempts.rs: the selected attempt's while one is picked).
pub fn open_agent(s: &mut State, r: &Obj, fx: &mut Vec<Effect>) {
    if s.ctx.web { return super::web::open_agent(s, r, fx); }
    if r.b("archivedAt") { return super::actions::open_panel(s); }
    if r.b("host") {
        if !r.at("link").b("pane") { return s.flash(format!("No agent has been on this yet. {} puts one on it.", key_name("delegate")), Ink::Yellow); }
        // Looked at through herdr's web UI this terminal must not become that agent's: the way back would not get through.
        if s.guest || s.viewed { return s.flash(format!("In the web UI, pick its agent in the sidebar under {}: “{}”. From here herdr's key for the way back would not get through while the web UI shows this pane.", r.s("host"), clean(if r.b("title") { r.s("title") } else { r.s("rid") })), Ink::Yellow); }
        s.stick = r.t("id");
        s.flash(format!("{}: opening…", r.s("host")), Ink::Muted);
        // Let the remote pane keep its place while the board shows the attachment.
        let j = super::actions::far(s, r, "reopen", json!({ "pane": r.at("link").t("pane"), "focus": false }), true);
        return fx.push(Effect::Run(j));
    }
    let Some(target) = agent_target(s, r) else {
        if let Some(c) = attempt_now(s, r) {
            return s.flash(format!("Attempt {} has no terminal {}.", c.s("letter"), if c.s("stage") == "queued" { "yet: it waits for a free slot" } else { "any more" }), Ink::Yellow);
        }
        return s.flash(format!("No agent has been on this yet. {} puts one on it.", key_name("delegate")), Ink::Yellow);
    };
    s.stick = r.t("id"); // whatever the task becomes while you are in there, you come back to it
    fx.push(Effect::Run(Job::OpenAgent { id: target.t("id"), popup: s.ctx.popup }));
}
