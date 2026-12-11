//! The one look-up of a task the command line names (docs/other-machines.md): a key, a `repo/n`, an attempt's id or
//! `<machine>:<any of those>`, to the machine that has it and its id there. A machine is named whole: by its board name
//! when no other machine shares it, else by its whole host (`vm-a.groupe-b.test`), never by a first DNS part two
//! machines share. Each machine that did not answer is kept in the answer, found or not.
use super::why::known_host;
use super::{machines, Machine};
use crate::err::Res;
use crate::json::*;

/// Where a named task is: `machine` None for this machine's, else that machine, its `name` as the board says it and
/// the task's `id` there. `silent`: a line for each machine asked that did not answer.
#[derive(Debug, Default)]
pub struct Found { pub machine: Option<Machine>, pub name: String, pub id: String, pub silent: Vec<String> }
impl Found {
    /// `<machine>:<id>` for another machine's task, the id alone for this one's.
    pub fn full(&self) -> String { if self.machine.is_some() { format!("{}:{}", self.name, self.id) } else { self.id.clone() } }
}

/// A machine's whole host: `vm-a.groupe-b.test` of `me@vm-a.groupe-b.test` or `ssh://me@[fd7a::1]:2200`.
pub fn host(m: &Machine) -> String {
    let k = known_host(&m.target);
    match k.strip_prefix('[') { Some(r) => r.split(']').next().unwrap_or("").to_string(), None => k }
}
/// The other machines the board knows, this one left out (herdr's list may hold it too).
pub fn others() -> Vec<Machine> { machines().into_iter().filter(|m| !crate::after::circle::is_me(&m.label)).collect() }
/// The name the board gives `m` among `all`: its label, or its whole host (its target, if even that is shared) when
/// another machine has the same label.
pub fn name_among(m: &Machine, all: &[Machine]) -> String {
    let shared = |f: &dyn Fn(&Machine) -> String| all.iter().filter(|o| f(o).eq_ignore_ascii_case(&f(m))).count() > 1;
    if !shared(&|o| o.label.clone()) { m.label.clone() } else if !shared(&|o| host(o)) { host(m) } else { m.target.clone() }
}
/// The other machine `label` names whole: its board name, its whole host or its target. None: no machine, or this one.
/// A label two machines share is refused, each named whole.
pub fn machine_named(label: &str) -> Res<Option<(Machine, String)>> {
    if crate::after::circle::is_me(label) { return Ok(None); }
    let all = others();
    let named: Vec<&Machine> = all.iter().filter(|m| [name_among(m, &all), host(m), m.target.clone()].iter().any(|n| n.eq_ignore_ascii_case(label))).collect();
    if let [m] = named.as_slice() { return Ok(Some(((*m).clone(), name_among(m, &all)))); }
    let shared: Vec<String> = all.iter().filter(|m| m.label.eq_ignore_ascii_case(label)).map(|m| name_among(m, &all)).collect();
    if shared.len() > 1 { crate::fail!("{label} names {} machines: {}. Name the one you mean.", shared.len(), shared.join(", ")); }
    Ok(None)
}

/// The task `r` names. With a machine (`vm-a:WEB-3`): that machine's, asked nothing here. Without: this machine's when
/// it has one (see docs/other-machines.md), else the one other machine that has it; several: refused, each named whole.
pub fn resolve(r: &str) -> Res<Found> {
    if let Some((label, rid)) = crate::after::far::split(r) {
        if let Some((m, name)) = machine_named(&label)? { return Ok(Found { machine: Some(m), name, id: rid, silent: vec![] }); }
        // This machine's own name (as `list` puts it before its tasks): its task, here.
        if crate::after::circle::is_me(&label) { return crate::store::tasks::find(&rid).map(|t| Found { id: t.t("id"), ..Default::default() }); }
    }
    let here = match crate::store::tasks::find(r) { Ok(t) => return Ok(Found { id: t.t("id"), ..Default::default() }), Err(e) => e };
    let all = others();
    let asked: Vec<_> = all.iter().cloned().map(|m| { let r = r.to_string(); std::thread::spawn(move || { let a = crate::after::far_ask::ask(&m, &[r]); (m, a) }) }).collect();
    let (mut found, mut silent): (Vec<Found>, Vec<String>) = (vec![], vec![]);
    for (m, a) in asked.into_iter().filter_map(|h| h.join().ok()) {
        let name = name_among(&m, &all);
        match a {
            // The task itself (`own`), an attempt as much as any: `id` is its parent's for an attempt. A machine
            // too old to say it is sent the name as typed.
            Ok(tasks) => found.extend(tasks.iter().filter(|t| t.b("found")).map(|t| Found { machine: Some(m.clone()), name: name.clone(), id: if t.b("own") { t.t("own") } else { r.to_string() }, silent: vec![] })),
            Err(why) => silent.push(super::everywhere::silent(&name, &why)),
        }
    }
    let and_silent = if silent.is_empty() { String::new() } else { format!(" ({})", silent.join("; ")) };
    match found.len() {
        1 => { let mut f = found.pop().unwrap_or_default(); f.silent = silent; Ok(f) }
        0 if silent.is_empty() => Err(here),
        0 => crate::fail!("{}{and_silent}", here.msg),
        _ => crate::fail!("{r} is on several machines: {}. Name the one you mean.{and_silent}", found.iter().map(|f| f.full()).collect::<Vec<_>>().join(", ")),
    }
}
/// Where a resolution was refused or found: the lines of the machines that did not answer, after `said`, and in an
/// object answer as `unreachable`.
pub fn with_silent(v: Value, said: String, silent: &[String]) -> (Value, String) {
    if silent.is_empty() { return (v, said); }
    let mut v = v;
    if let Some(o) = v.as_object_mut() { o.put("unreachable", json!(silent)); }
    (v, silent.iter().fold(said, |s, l| format!("{s}\n{l}")))
}
