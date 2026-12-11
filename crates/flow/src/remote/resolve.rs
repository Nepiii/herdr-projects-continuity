//! The one look-up of a task the command line names (docs/other-machines.md): a key, a `repo/n`, an attempt's id or
//! `<machine>:<any of those>`. A machine is named by the name `herdr-projects machines` gives it, compared whole, and
//! this machine by its own; a name two machines share names neither. A name alone is this machine's task when it has
//! one. Only a reading (`details`, `show`) finds a name alone on another machine; an action on another machine's task
//! takes its full id, which the refusal gives. Each machine asked that did not answer is named, found or not.
use super::{machines, Machine};
use crate::err::{Error, Res};
use crate::json::*;

/// Where a named task is: `machine` None for this machine's, else that machine and the task's `id` there. `silent`: a
/// line for each machine asked that did not answer.
#[derive(Debug, Default)]
pub struct Found { pub machine: Option<Machine>, pub id: String, pub silent: Vec<String> }
impl Found {
    /// `<machine>:<id>` for another machine's task, the id alone for this one's.
    pub fn full(&self) -> String { match &self.machine { Some(m) => format!("{}:{}", m.label, self.id), None => self.id.clone() } }
}

/// This machine's name, as `herdr-projects machines` says it.
pub fn me() -> String { super::check::hostname() }
/// The other machines the board knows: every one but the one named as this machine is.
pub fn others() -> Vec<Machine> { let me = me(); machines().into_iter().filter(|m| m.label != me).collect() }
/// The other machine `name` names, whole, with that name. None: no other machine (this one, or none). A name two
/// machines share is refused.
pub fn machine_named(name: &str) -> Res<Option<(Machine, String)>> {
    let named: Vec<Machine> = others().into_iter().filter(|m| m.label == name).collect();
    match named.as_slice() {
        [] => Ok(None),
        [m] => Ok(Some((m.clone(), name.to_string()))),
        _ => crate::fail!("{name} names {} machines the board knows ({}): give each a name of its own (herdr machine list, or the board.machines setting).", named.len(), named.iter().map(|m| m.target.as_str()).collect::<Vec<_>>().join(", ")),
    }
}

/// The task `r` names. With a machine (`vm-a:WEB-3`): that machine's. Alone: this machine's when it has one, else
/// asked of every other machine: for a reading (`reads`), the one that has it; for an action, refused with the full id
/// to type. Several: refused, each id said whole.
pub fn resolve(r: &str, reads: bool) -> Res<Found> {
    if let Some((name, rid)) = crate::after::far::split(r) {
        if name == me() { return crate::store::tasks::find(&rid).map(|t| Found { id: t.t("id"), ..Default::default() }); }
        if let Some((m, _)) = machine_named(&name)? { return Ok(Found { machine: Some(m), id: rid, silent: vec![] }); }
    }
    let here = match crate::store::tasks::find(r) { Ok(t) => return Ok(Found { id: t.t("id"), ..Default::default() }), Err(e) => e };
    let asked: Vec<_> = others().into_iter().map(|m| { let r = r.to_string(); std::thread::spawn(move || { let a = crate::after::far_ask::ask(&m, &[r]); (m, a) }) }).collect();
    let (mut found, mut silent): (Vec<Found>, Vec<String>) = (vec![], vec![]);
    for (m, a) in asked.into_iter().filter_map(|h| h.join().ok()) {
        match a {
            // The task itself (`own`), an attempt as much as any: `id` is its parent's for an attempt. A machine
            // too old to say it is sent the name as typed.
            Ok(tasks) => found.extend(tasks.iter().filter(|t| t.b("found")).map(|t| Found { machine: Some(m.clone()), id: if t.b("own") { t.t("own") } else { r.to_string() }, silent: vec![] })),
            Err(why) => silent.push(super::everywhere::silent(&m.label, &why)),
        }
    }
    let ids = found.iter().map(|f| f.full()).collect::<Vec<_>>().join(", ");
    match found.len() {
        0 => Err(with_lines(here, &silent)),
        1 if reads => { let mut f = found.pop().unwrap_or_default(); f.silent = silent; Ok(f) }
        1 => Err(with_lines(Error::new(format!("{r} is no task of this machine: it is {ids}. Name it so: its machine first. Nothing was done.")), &silent)),
        _ => Err(with_lines(Error::new(format!("{r} is on several machines: {ids}. Name the one you mean. Nothing was done.")), &silent)),
    }
}
/// A refusal with a line after it for each machine that did not answer.
pub fn with_lines(mut e: Error, silent: &[String]) -> Error { for l in silent { e.msg.push_str(&format!("\n{l}")); } e }
/// An answer with the lines of the machines that did not answer after it, and in an object answer as `unreachable`.
pub fn with_silent(v: Value, said: String, silent: &[String]) -> (Value, String) {
    if silent.is_empty() { return (v, said); }
    let mut v = v;
    if let Some(o) = v.as_object_mut() { o.put("unreachable", json!(silent)); }
    (v, silent.iter().fold(said, |s, l| format!("{s}\n{l}")))
}
