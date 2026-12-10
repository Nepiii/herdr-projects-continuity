//! The token net (`limite-budget`): the motif that only the board sets on a task stopped at `limit.tokens`
//! (`blocked.motif`, with no `at`: it is no report of its agent's), and what it keeps from everyone but the human:
//! starting that task again, and changing a `limit.*`.
use super::run::stopped_at_limit;
use crate::err::Res;
use crate::json::*;
use crate::store::tasks::Task;

pub const MOTIF: &str = "limite-budget";
/// Is the task stopped at its tokens?
pub fn stopped(t: &Task) -> bool { stopped_at_limit(t) && t.at("limitStop").s("what") == "tokens" }
/// The motif, from this stop on.
pub fn mark(t: &mut Obj) { let m = json!({ "motif": MOTIF, "msg": t.at("msg") }); t.put("blocked", m); }
/// No longer. The motif of a wait its agent reported is left as it is.
pub fn unmark(t: &mut Obj) { if t.at("blocked").s("motif") == MOTIF { t.put("blocked", Value::Null); } }
/// Only the human carries on with a task stopped at its tokens, or ends it.
pub fn held(t: &Task) -> Res<()> {
    if stopped(t) && !crate::who_speaks::you() { crate::refuse!("{} reached its tokens ({MOTIF}): only the human carries on with it (retry) or takes it as it is (finish).", t.s("id")); }
    Ok(())
}
/// Only the human changes a limit. `names`: the settings a command changes.
pub fn settings<'a>(names: impl IntoIterator<Item = &'a str>) -> Res<()> {
    if let Some(n) = names.into_iter().find(|n| n.starts_with("limit.")) { if !crate::who_speaks::you() { crate::refuse!("{n}: only the human changes a limit. Nothing was changed."); } }
    Ok(())
}
/// Settings a session sends with a task from another machine: the limits it already had from the human, none of theirs.
pub fn carried(t: &Task, sent: &mut Obj) {
    sent.retain(|n, _| !n.starts_with("limit."));
    if let Some(had) = t.at("carried").o("settings") { for (n, v) in had.iter().filter(|(n, _)| n.starts_with("limit.")) { sent.put(n, v.clone()); } }
}
