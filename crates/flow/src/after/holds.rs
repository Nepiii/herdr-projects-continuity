//! Which queued tasks a task holds up: those delegated after it (stage `after`, after.rs) that still wait for it, on
//! this machine and on the others the board shows. Another machine's row has `host` (its label) and `rid` (its id
//! there); what it waits for is named as its own machine names it, so a task of that machine is its bare id there and
//! one of another machine is `<label>:<id>`, by that machine's own label, which its list of machines tells (never a
//! guess: a label it has no machine of this board for names no task here).
use super::{far::is_far, STAGE};
use crate::json::*;

/// A task as a row names it: its machine's label (none for this machine) in small letters, and its id there.
type Place = (Option<String>, String);
fn place_of(r: &Obj) -> Place {
    if r.b("host") { (Some(r.s("host").to_lowercase()), if r.b("rid") { r.t("rid") } else { r.s("id").split_once(':').map(|x| x.1.to_string()).unwrap_or_default() }) } else { (None, r.t("id")) }
}
/// What a waiting row names, as a place. A task of another machine's row named by a machine of its own is found
/// through `far`: for each machine label, what that machine calls the machines of its list and which machine each is
/// here ("" this one, remote/sidebar.rs: far_labels). A name it has no answer for is of no task here.
fn named(w: &Obj, e: &str, far: &Far) -> Option<Place> {
    let host = w.b("host").then(|| w.s("host").to_lowercase());
    if !is_far(e) { return Some((host, e.to_string())); }
    let (l, id) = e.split_once(':').unwrap_or(("", e));
    let l = l.to_lowercase();
    let Some(h) = host else { return Some((Some(l), id.to_string())) };
    // only its list says which machine the name is: none there (or one it names twice), no task here
    let (_, here) = far.get(&h)?.iter().find(|(n, _)| *n == l)?;
    Some((if here.is_empty() { None } else { Some(here.clone()) }, id.to_string()))
}
/// Each other machine's label here (small letters), with its names for the machines of its list (far_labels).
pub type Far = std::collections::HashMap<String, Vec<(String, String)>>;
/// Does the row of a queued task still wait for the task of row `r`?
pub fn waits_for(w: &Obj, r: &Obj, far: &Far) -> bool {
    let at = place_of(r);
    w.s("stage") == STAGE && !w.b("archivedAt") && w.s("id") != r.s("id") && strings(w.at("afterLeft")).iter().any(|e| named(w, e, far).as_ref() == Some(&at))
}
/// The queued rows among `rows` that wait for the task of row `r`, in their order.
pub fn held<'a>(r: &Obj, rows: &'a [&'a Obj], far: &Far) -> Vec<&'a Obj> { rows.iter().copied().filter(|w| waits_for(w, r, far)).collect() }
/// "holds up DEMO-19, DEMO-22", from the names the board put on the row (`holdsUp`); empty when it holds up none.
pub fn line(r: &Obj) -> String {
    let n = strings(r.at("holdsUp"));
    if n.is_empty() { String::new() } else { format!("holds up {}", n.join(", ")) }
}
