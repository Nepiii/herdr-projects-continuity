//! GitHub's checks the board does not look at for one task (`merge.ignoreChecks`): named checks or commit statuses,
//! in any case, that it neither waits for nor counts as passed or failed, for a merge by itself or on your yes. They
//! stay listed in the task's details, marked ignored.
use crate::json::*;
use crate::store::settings::lookup::setting;
use crate::store::settings::values::list_of;

/// The names ignored for this task: none by default.
pub fn names(t: &Obj) -> Vec<String> { list_of(&setting("merge.ignoreChecks", Some(t))).into_iter().filter(|n| !n.eq_ignore_ascii_case("none")).collect() }
/// Is this name one of them?
pub fn is(names: &[String], name: &str) -> bool { names.iter().any(|n| n.eq_ignore_ascii_case(name.trim())) }
/// The checks listed, without the ignored ones.
pub fn kept(t: &Obj, listed: &[Value]) -> Vec<Value> {
    let names = names(t);
    if names.is_empty() { return listed.to_vec(); }
    listed.iter().filter(|c| !is(&names, &super::checks::name(c))).cloned().collect()
}
/// Names (checks waited for, required, workflows), without the ignored ones.
pub fn drop(t: &Obj, list: Vec<String>) -> Vec<String> { let names = names(t); list.into_iter().filter(|n| !is(&names, n)).collect() }
