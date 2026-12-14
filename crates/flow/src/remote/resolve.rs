//! A reading (`details`, `show`) of a task on any machine (docs/other-machines.md): a key, a `repo/n`, an attempt's id
//! or `<machine>:<any of those>`. A machine is named by the name `herdr-projects machines` gives it, compared whole, and
//! this machine by its own. A name two machines share, or another machine's that is this machine's own, is a clash in
//! the board's machines: that machine is never asked, its name never resolved, here or there. A name alone is this
//! machine's task when it has one, else the one other machine's that has it. Each machine not asked or that did not
//! answer is named, found or not. Actions on another machine's task are remote/act.rs's, as they were.
use super::{machines, Machine};
use crate::err::{Error, Res};
use crate::json::*;

/// Where a named task is: `machine` None for this machine's, else that machine and the task's `id` there. `silent`: a
/// line for each machine not asked or that did not answer.
#[derive(Debug, Default)]
pub struct Found { pub machine: Option<Machine>, pub id: String, pub silent: Vec<String> }

/// This machine's name, as `herdr-projects machines` says it.
pub fn me() -> String { super::check::hostname() }
/// Why another machine's name is not its own alone (`all`: the board's other machines), or None.
pub fn clash(m: &Machine, all: &[Machine]) -> Option<String> {
    let fix = "give each a name of its own (herdr machine list, or the board.machines setting)";
    if m.label == me() { return Some(format!("its name {} is this machine's too: {fix}", m.label)); }
    let same: Vec<&str> = all.iter().filter(|o| o.label == m.label).map(|o| o.target.as_str()).collect();
    (same.len() > 1).then(|| format!("{} machines are named {} ({}): {fix}", same.len(), m.label, same.join(", ")))
}
/// One reading of the board's other machines, sorted: those to ask, and those whose names clash, each with why.
pub fn sorted(all: &[Machine]) -> (Vec<Machine>, Vec<(Machine, String)>) {
    let (mut ask, mut clashes) = (vec![], vec![]);
    for m in all { match clash(m, all) { Some(why) => clashes.push((m.clone(), why)), None => ask.push(m.clone()) } }
    (ask, clashes)
}
/// The other machine `name` names, whole. None: none does (`name` may be this machine's). A name in a clash is refused.
pub fn machine_named(name: &str) -> Res<Option<(Machine, String)>> {
    let all = machines();
    let named: Vec<&Machine> = all.iter().filter(|m| m.label == name).collect();
    match named.as_slice() {
        [] => Ok(None),
        [m] if clash(m, &all).is_none() => Ok(Some(((*m).clone(), name.to_string()))),
        [m, ..] => crate::fail!("{name}: {}. Nothing was done.", clash(m, &all).unwrap_or_default()),
    }
}
/// The one other machine an action names `name` (case does not matter), of `all`. None: none does. A name two machines
/// share, or this machine's, is refused, as a reading refuses it: never the first machine of that name.
pub fn acted_on(name: &str, all: &[Machine]) -> Res<Option<Machine>> {
    let named: Vec<&Machine> = all.iter().filter(|m| m.label.eq_ignore_ascii_case(name)).collect();
    let Some(m) = named.first().map(|m| (*m).clone()) else { return Ok(None) };
    match clash(&m, all).or_else(|| (named.len() > 1).then(|| format!("{} machines are named {name}", named.len()))) { Some(why) => crate::fail!("{name}: {why}. Nothing was done."), None => Ok(Some(m)) }
}
/// The line that names a machine in a clash, which was not asked.
pub fn unasked(label: &str, why: &str) -> String { format!("{label} was not asked: {why}") }

/// How a refusal of a name on several machines starts, each id with its machine after it.
pub const SEVERAL: &str = "That name is on several machines: ";
/// The task `r` names, for a reading. With a machine (`vm-a:WEB-3`): that machine's. Alone: this machine's when it has
/// one, else the one other machine's that has it; several: refused, each id said with its machine.
pub fn resolve(r: &str) -> Res<Found> {
    if let Some((name, rid)) = crate::after::far::split(r) {
        // A name in a clash is refused before it could be taken for this machine's.
        if let Some((m, _)) = machine_named(&name)? { return Ok(Found { machine: Some(m), id: rid, silent: vec![] }); }
        if name == me() { return crate::store::tasks::find(&rid).map(|t| Found { id: t.t("id"), ..Default::default() }); }
    }
    let here = match crate::store::tasks::find(r) { Ok(t) => return Ok(Found { id: t.t("id"), ..Default::default() }), Err(e) => e };
    let (ask, clashed) = sorted(&machines());
    let asked: Vec<_> = ask.into_iter().map(|m| { let r = r.to_string(); std::thread::spawn(move || { let a = crate::after::far_ask::ask(&m, &[r]); (m, a) }) }).collect();
    let (mut found, mut silent): (Vec<Found>, Vec<String>) = (vec![], clashed.iter().map(|(m, why)| unasked(&m.label, why)).collect());
    for (m, a) in asked.into_iter().filter_map(|h| h.join().ok()) {
        match a {
            // The task itself (`own`), an attempt as much as any: `id` is its parent's for an attempt. A machine
            // too old to say it is asked by the name as typed.
            Ok(tasks) => found.extend(tasks.iter().filter(|t| t.b("found")).map(|t| Found { machine: Some(m.clone()), id: if t.b("own") { t.t("own") } else { r.to_string() }, silent: vec![] })),
            Err(why) => silent.push(super::everywhere::silent(&m.label, &why)),
        }
    }
    match found.len() {
        0 => Err(with_lines(here, &silent)),
        1 => { let mut f = found.pop().unwrap_or_default(); f.silent = silent; Ok(f) }
        _ => Err(with_lines(Error::new(format!("{SEVERAL}{}. Name the one you mean.", found.iter().map(|f| format!("{}:{}", f.machine.as_ref().map(|m| m.label.as_str()).unwrap_or(""), f.id)).collect::<Vec<_>>().join(", "))), &silent)),
    }
}
/// `details` or `show` of another machine's task, read there. Its answer is that machine's, each task its texts name
/// written with that machine (remote/words.rs: its titles and descriptions as it sent them), and its `machine` added.
pub fn read_there(cmd: &str, m: &Machine, id: &str) -> Res<(Value, String)> {
    let req = json!({ "action": cmd, "id": id, "by": crate::who_speaks::speaker() });
    let j = match super::ask(m, "do", Some(&req), 30000) { Ok(j) => j, Err(why) => crate::fail!("{}", super::why::unanswered(&m.label, &why)) };
    if !j.b("ok") {
        if j.s("msg").starts_with("Unknown action") { crate::fail!("{} runs an older version of herdr-projects that cannot {cmd} its task from another machine: update it there first.", m.label); }
        crate::fail!("{}", super::act::qualified(&m.label, id, &j));
    }
    let mut v = if cmd == "show" { j.at("show").clone() } else { j.at("details").clone() };
    super::words::all(&m.label, j.at("names"), &mut v);
    if let Some(o) = v.as_object_mut() {
        o.put("machine", m.label.clone());
        // Its id, from an older version too, which sends no names: the task it is (that machine's), with its machine.
        if let Some(t) = o.get_mut("task").and_then(|t| t.as_object_mut()) { if t.b("id") && !t.s("id").starts_with(&format!("{}:", m.label)) { let q = crate::after::far::id_of(&m.label, id); t.put("id", q); } }
    }
    let said = if cmd == "show" { super::words::shown(&m.label, j.at("names"), j.s("msg")) } else { serde_json::to_string_pretty(&v).unwrap_or_default() };
    Ok((v, said))
}
/// A refusal with a line after it for each machine not asked or that did not answer.
pub fn with_lines(mut e: Error, silent: &[String]) -> Error { for l in silent { e.msg.push_str(&format!("\n{l}")); } e }
/// An answer with those lines after it, and in an object answer as `unreachable`.
pub fn with_silent(v: Value, said: String, silent: &[String]) -> (Value, String) {
    if silent.is_empty() { return (v, said); }
    let mut v = v;
    if let Some(o) = v.as_object_mut() { o.put("unreachable", json!(silent)); }
    (v, silent.iter().fold(said, |s, l| format!("{s}\n{l}")))
}
/// Words shown as they are, with no key of this machine put in: `list` (which puts them in its own lines itself) and a
/// reading of another machine's task, whose ids are that machine's.
pub fn as_is(cmd: &str, pinned: bool, v: &Value) -> bool {
    (["list", "ls"].contains(&cmd) && !pinned) || (["details", "show"].contains(&cmd) && v.get("machine").is_some_and(|m| m.is_string()))
}
