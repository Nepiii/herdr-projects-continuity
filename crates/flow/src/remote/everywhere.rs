//! The command line on every machine (docs/other-machines.md): `list` with the tasks of each other machine that answers,
//! each named by its machine first (`vm-b:WEB-108`), and a task named without a machine (`details WEB-108`) found on
//! another machine when this one has none by that name. A machine that does not answer is named with why, never left out.
//! Only the command line asks: never the door, so two machines that know each other never ask each other in a loop.
use super::why::{not_list, unanswered};
use super::{ask, machines, Machine};
use crate::err::Res;
use crate::json::*;

/// How long `list` and a name's look-up wait for a machine.
const ASK_MS: u64 = 15000;

/// What one other machine answered: its tasks, or why there are none.
pub struct Heard { pub label: String, pub answer: Result<Vec<Obj>, String> }

/// The other machines the board knows, this one left out (herdr's list may hold it too).
fn others() -> Vec<Machine> { machines().into_iter().filter(|m| !crate::after::circle::is_me(&m.label)).collect() }

/// Every other machine's tasks, each asked on a thread of its own, in the board's order of machines.
pub fn lists() -> Vec<Heard> {
    let asked: Vec<_> = others().into_iter().map(|m| std::thread::spawn(move || {
        let answer = match ask(&m, "list", None, ASK_MS) {
            Ok(j) if j.at("tasks").is_array() => Ok(j.arr("tasks").iter().filter_map(|t| t.as_object().cloned()).collect()),
            Ok(j) => Err(not_list(&j, &m.label, &m.target).t("line")),
            Err(why) => Err(why.t("line")),
        };
        Heard { label: m.label, answer }
    })).collect();
    asked.into_iter().filter_map(|h| h.join().ok()).collect()
}
/// A task of another machine as a person names it: its machine, then its key there (`vm-b:WEB-108`), or its id.
pub fn name(label: &str, t: &Obj) -> String {
    let n = t.s("id").rsplit('/').next().filter(|n| !n.is_empty() && n.bytes().all(|b| b.is_ascii_digit())).unwrap_or("");
    format!("{label}:{}", if t.b("key") && !n.is_empty() { format!("{}-{n}", t.s("key")) } else { t.t("id") })
}
/// The line that names a machine that did not answer, and why.
pub fn silent(label: &str, why: &str) -> String { unanswered(label, &json!({ "line": why })) }

/// The commands that reach another machine's task by a name given alone (remote/act.rs).
pub fn reaches(cmd: &str) -> bool { super::act::ACTIONS.iter().any(|(c, _)| *c == cmd) }
/// The command's task, named without a machine and not on this one: named by the one other machine that has it, by
/// its id there (`vm-b:web/108`, which its repo's settings are found by), so the command goes there, with a line for
/// each machine that did not answer. None: nothing to change (named with its machine, found here, or not a
/// command that reaches another machine). Found on several: refused, each full name said. Found nowhere: refused as
/// this machine refuses it, with each machine that did not answer named.
pub fn located(cmd: &str, pos: &[String]) -> Res<Option<(String, Vec<String>)>> {
    let Some(r) = pos.get(1).filter(|r| reaches(cmd) && !r.is_empty()) else { return Ok(None) };
    if crate::after::far::split(r).is_some() { return Ok(None); }
    let Err(here) = crate::store::tasks::find(r) else { return Ok(None) };
    let list = others();
    if list.is_empty() { return Ok(None); }
    let asked: Vec<_> = list.into_iter().map(|m| { let r = r.clone(); std::thread::spawn(move || (m.label.clone(), crate::after::far_ask::ask(&m, &[r]))) }).collect();
    let (mut found, mut silent_ones) = (vec![], vec![]);
    for (label, a) in asked.into_iter().filter_map(|h| h.join().ok()) {
        match a {
            Ok(tasks) => found.extend(tasks.iter().filter(|t| t.b("found")).map(|t| (format!("{label}:{}", t.t("id")), format!("{label}:{}", if t.b("name") { t.t("name") } else { t.t("id") })))),
            Err(why) => silent_ones.push(silent(&label, &why)),
        }
    }
    match found.len() {
        1 => Ok(found.pop().map(|(id, _)| (id, silent_ones))),
        0 if silent_ones.is_empty() => Err(here),
        0 => crate::fail!("{} ({})", here.msg, silent_ones.join("; ")),
        _ => crate::fail!("{r} is on several machines: {}. Name the one you mean.", found.iter().map(|f| f.1.as_str()).collect::<Vec<_>>().join(", ")),
    }
}
