//! `list` on every machine (docs/other-machines.md): the tasks of each other machine that answers, each named by its
//! machine first (`vm-b:WEB-108`), by the name `herdr-projects machines` gives it (remote/resolve.rs). A machine that
//! does not answer is named with why, never left out. Only the command line asks: never the door, so two
//! machines that know each other never ask each other in a loop.
use super::resolve::{clashes, others, unasked};
use super::why::{not_list, unanswered};
use super::ask;
use crate::json::*;

/// How long `list` waits for a machine.
const ASK_MS: u64 = 15000;

/// What one other machine answered: its tasks, or why there are none. `label`: its name on the board. `asked`: false
/// for a machine whose name clashes (remote/resolve.rs), which is never asked.
pub struct Heard { pub label: String, pub answer: Result<Vec<Obj>, String>, pub asked: bool }
impl Heard {
    /// The line that names it when it has no tasks to show, and why.
    pub fn line(&self, why: &str) -> String { if self.asked { silent(&self.label, why) } else { unasked(&self.label, why) } }
}

/// Every other machine's tasks, each asked on a thread of its own, in the board's order of machines.
pub fn lists() -> Vec<Heard> {
    let asked: Vec<_> = others().into_iter().map(|m| { let label = m.label.clone(); std::thread::spawn(move || {
        let answer = match ask(&m, "list", None, ASK_MS) {
            Ok(j) if j.at("tasks").is_array() => Ok(j.arr("tasks").iter().filter_map(|t| t.as_object().cloned()).collect()),
            Ok(j) => Err(not_list(&j, &label, &m.target).t("line")),
            Err(why) => Err(why.t("line")),
        };
        Heard { label, answer, asked: true }
    }) }).collect();
    let mut heard: Vec<Heard> = asked.into_iter().filter_map(|h| h.join().ok()).collect();
    heard.extend(clashes().into_iter().map(|(m, why)| Heard { label: m.label, answer: Err(why), asked: false }));
    heard
}
/// Another machine's task as this machine shows it: every id in it with its machine first (`vm-b:web/108`, remote/far_ids.rs).
pub fn shown(label: &str, t: &Obj) -> Obj { super::far_ids::qualify_value(label, &Value::Object(t.clone())).as_object().cloned().unwrap_or_default() }
/// Its key there (`WEB-108`), only for `list --query` to find it by: never shown.
pub fn key_there(t: &Obj) -> String {
    let n = t.s("id").rsplit('/').next().filter(|n| !n.is_empty() && n.bytes().all(|b| b.is_ascii_digit())).unwrap_or("");
    if t.b("key") && !n.is_empty() { format!("{}-{n}", t.s("key")) } else { String::new() }
}
/// The line that names a machine that did not answer, and why.
pub fn silent(label: &str, why: &str) -> String { unanswered(label, &json!({ "line": why })) }
