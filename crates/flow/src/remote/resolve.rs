//! The one look-up of a task the command line names (docs/other-machines.md): a key, a `repo/n`, an attempt's id or
//! `<machine>:<any of those>`. A machine is named by the name `herdr-projects machines` gives it, compared whole, and
//! this machine by its own. A name two machines share, or another machine's that is this machine's own, is a clash in
//! the board's machines: that machine is never asked, its name never resolved, here or there. A name alone is this machine's task when it has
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
/// Why another machine's name is not its own alone (`all`: the board's other machines), or None.
pub fn clash(m: &Machine, all: &[Machine]) -> Option<String> {
    let fix = "give each a name of its own (herdr machine list, or the board.machines setting)";
    if m.label == me() { return Some(format!("its name {} is this machine's too: {fix}", m.label)); }
    let same: Vec<&str> = all.iter().filter(|o| o.label == m.label).map(|o| o.target.as_str()).collect();
    (same.len() > 1).then(|| format!("{} machines are named {} ({}): {fix}", same.len(), m.label, same.join(", ")))
}
/// The board's other machines whose names clash, each with why: never asked.
pub fn clashes() -> Vec<(Machine, String)> { let all = machines(); all.iter().filter_map(|m| clash(m, &all).map(|w| (m.clone(), w))).collect() }
/// The other machines the board asks: every one whose name is its own alone.
pub fn others() -> Vec<Machine> { let all = machines(); all.iter().filter(|m| clash(m, &all).is_none()).cloned().collect() }
/// The other machine `name` names, whole, with that name. None: none does (`name` may be this machine's). A name in a
/// clash is refused.
pub fn machine_named(name: &str) -> Res<Option<(Machine, String)>> {
    let all = machines();
    let named: Vec<&Machine> = all.iter().filter(|m| m.label == name).collect();
    match named.as_slice() {
        [] => Ok(None),
        [m] if clash(m, &all).is_none() => Ok(Some(((*m).clone(), name.to_string()))),
        [m, ..] => crate::fail!("{name}: {}. Nothing was done.", clash(m, &all).unwrap_or_default()),
    }
}
/// The line that names a machine in a clash, which was not asked.
pub fn unasked(label: &str, why: &str) -> String { format!("{label} was not asked: {why}") }

/// The task `r` names. With a machine (`vm-a:WEB-3`): that machine's. Alone: this machine's when it has one, else
/// asked of every other machine: for a reading (`reads`), the one that has it; for an action, refused with the full id
/// to type. Several: refused, each id said whole.
pub fn resolve(r: &str, reads: bool) -> Res<Found> {
    if let Some((name, rid)) = crate::after::far::split(r) {
        // A name in a clash is refused before it could be taken for this machine's.
        if let Some((m, _)) = machine_named(&name)? { return Ok(Found { id: real_id(&m, &rid)?, machine: Some(m), silent: vec![] }); }
        if name == me() { return crate::store::tasks::find(&rid).map(|t| Found { id: t.t("id"), ..Default::default() }); }
    }
    let here = match crate::store::tasks::find(r) { Ok(t) => return Ok(Found { id: t.t("id"), ..Default::default() }), Err(e) => e };
    let asked: Vec<_> = others().into_iter().map(|m| { let r = r.to_string(); std::thread::spawn(move || { let a = crate::after::far_ask::ask(&m, &[r]); (m, a) }) }).collect();
    let (mut found, mut silent): (Vec<Found>, Vec<String>) = (vec![], clashes().iter().map(|(m, why)| unasked(&m.label, why)).collect());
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
        // The name as typed is not said again: a key of this machine would be put in its place.
        1 => Err(with_lines(Error::new(format!("No task of this machine is named so: it is {ids}. Name it so, its machine first. Nothing was done.")), &silent)),
        _ => Err(with_lines(Error::new(format!("That name is on several machines: {ids}. Name the one you mean. Nothing was done.")), &silent)),
    }
}
/// The task's real id on machine `m` (`repo/n`, an attempt's own), for a name there that is not one already (a key, a
/// number): asked of that machine, so that no key is ever said for another machine's task.
fn real_id(m: &Machine, rid: &str) -> Res<String> {
    let plain = rid.split_once('/').is_some_and(|(r, n)| !r.is_empty() && !n.is_empty() && n.trim_end_matches(['a', 'b', 'c', 'd', 'e']).bytes().all(|b| b.is_ascii_digit()));
    if plain { return Ok(rid.to_string()); }
    match crate::after::far_ask::ask(m, &[rid.to_string()]) {
        Ok(tasks) => match tasks.iter().find(|t| t.b("found")) {
            Some(t) => Ok(if t.b("own") { t.t("own") } else { t.t("id") }),
            None => crate::fail!("{} has no task named so. Nothing was done.", m.label),
        },
        Err(why) => crate::fail!("{}", super::everywhere::silent(&m.label, &why)),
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
