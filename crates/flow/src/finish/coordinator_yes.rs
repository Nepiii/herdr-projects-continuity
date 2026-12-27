//! Your yes, given by a coordinator: under `approve.coordinator yes` a coordinator's `approve` and `approve --anyway`
//! pass as yours, risky tasks too, and so does its restart of a task stopped at the review limit; a task's session never
//! does. Only you change that setting. Each such yes is kept on its task (`coordinatorApprovals`) and told to
//! `board.notify` (docs/who-speaks.md).
use crate::clock::now;
use crate::err::Res;
use crate::json::*;
use crate::status_words::who::COORDINATOR;
use crate::store::settings::lookup::setting_text;
use crate::store::tasks::{list, ListOpts, Task};

pub const SETTING: &str = "approve.coordinator";
/// What `board.notify`'s command gets as `HERDR_PROJECTS_EVENT`.
pub const EVENT: &str = "approuvé par un coordinateur";
/// The same for a restart by an ordinary session.
const SESSION_EVENT: &str = "relancé par une session";

/// A coordinator speaks, and no task's pane is the one it speaks from (a task's session whose folder is a
/// coordinator's is still a session).
pub fn by_coordinator() -> bool {
    if crate::who_speaks::speaker() != COORDINATOR { return false; }
    let pane = crate::util::env_val("HERDR_PANE_ID").unwrap_or_default();
    let tasks = list(ListOpts { include_archived: true, attempts: true, ..Default::default() });
    pane.is_empty() || crate::flow::pane_owner::whose(tasks, &crate::herdr::cli::current_socket(), &pane).is_none()
}
/// Is it a coordinator's yes that `approve.coordinator yes` lets pass as yours?
pub fn delegated() -> bool { allowed() && by_coordinator() }
/// Is `approve.coordinator` `yes`?
pub fn allowed() -> bool { setting_text(SETTING, None) == "yes" }
/// How a session that is refused takes it to the coordinator of the task's repo: the command it runs itself.
pub fn way(t: &Obj, what: &str) -> String { format!("herdr-projects coordinator --project {} tell \"<{what}>\"", t.s("id").split('/').next().unwrap_or_default()) }
/// May this yes be given as yours: yours, or a coordinator's under `approve.coordinator yes`.
pub fn as_yours() -> bool { crate::who_speaks::you() || delegated() }
/// Only you change `approve.coordinator`. `names`: the settings a command changes.
pub fn settings<'a>(names: impl IntoIterator<Item = &'a str>) -> Res<()> {
    if names.into_iter().any(|n| n == SETTING) && !crate::who_speaks::you() { crate::refuse!("{SETTING}: only the human lets a coordinator say yes in their place. Nothing was changed."); }
    Ok(())
}
/// Kept on the task, in the change that starts its merge: who, when, `--anyway` or not, its reason (`--why`), its class of risk.
pub fn note(t: &mut Task, anyway: bool, why: &str) { keep(t, if why.trim().is_empty() { json!({ "anyway": anyway }) } else { json!({ "anyway": anyway, "why": why.trim() }) }); }
/// The same for its restart of a task stopped at the review limit (`what`: `relance`), or an ordinary session's
/// (session_restart.rs). `who`: what is kept of the one that did it.
pub fn note_restart(t: &mut Task, who: Value) { let mut o = obj(who); o.put("what", RESTART); keep(t, Value::Object(o)); }
const RESTART: &str = "relance";
fn keep(t: &mut Task, what: Value) {
    let by = crate::autopilot::turn::caller().map(|c| c.name()).unwrap_or_else(|| "coordinator".into());
    let class = if t.at("risk").s("class").is_empty() { "inconnue".to_string() } else { t.at("risk").t("class") };
    let mut one = json!({ "at": now(), "by": by });
    for (k, v) in obj(what) { one[k] = v; }
    one["risk"] = json!(class);
    let mut all = t.arr("coordinatorApprovals").to_vec();
    all.push(one);
    t.put("coordinatorApprovals", all);
}
/// Told to `board.notify`'s command (not the bell, nor `none`), once the merge (or the restart) was started.
pub fn tell(t: &Task) {
    let Some(last) = t.arr("coordinatorApprovals").last().cloned() else { return };
    let how = setting_text("board.notify", None);
    if how == "none" || how == "bell" { return; }
    let how_said = if last.s("what") == RESTART { "relancé à la limite de revue par" } else { "approuvé par" };
    let title = format!("{} ; {how_said} {}{}, classe {}", t.s("title"), last.s("by"), if last.b("anyway") { " (--anyway)" } else { "" }, last.s("risk"));
    let title = if last.b("why") { format!("{title} ; raison : {}", last.s("why")) } else { title };
    let event = if last.b("session") { SESSION_EVENT } else { EVENT };
    crate::runner::detached_sh(&how, &[("HERDR_PROJECTS_ID", t.t("id")), ("HERDR_PROJECTS_TITLE", title), ("HERDR_PROJECTS_EVENT", event.into())]);
}
