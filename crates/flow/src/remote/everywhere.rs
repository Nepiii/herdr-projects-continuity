//! `list` on every machine (docs/other-machines.md): the tasks of each other machine that answers, each named by its
//! machine first (`vm-b:WEB-108`), the machine named whole where two share a first DNS part (remote/resolve.rs). A
//! machine that does not answer is named with why, never left out. Only the command line asks: never the door, so two
//! machines that know each other never ask each other in a loop.
use super::resolve::{name_among, others};
use super::why::{not_list, unanswered};
use super::ask;
use crate::json::*;

/// How long `list` waits for a machine.
const ASK_MS: u64 = 15000;

/// What one other machine answered: its tasks, or why there are none. `label`: its name on the board.
pub struct Heard { pub label: String, pub answer: Result<Vec<Obj>, String> }

/// Every other machine's tasks, each asked on a thread of its own, in the board's order of machines.
pub fn lists() -> Vec<Heard> {
    let all = others();
    let asked: Vec<_> = all.iter().cloned().map(|m| { let label = name_among(&m, &all); std::thread::spawn(move || {
        let answer = match ask(&m, "list", None, ASK_MS) {
            Ok(j) if j.at("tasks").is_array() => Ok(j.arr("tasks").iter().filter_map(|t| t.as_object().cloned()).collect()),
            Ok(j) => Err(not_list(&j, &label, &m.target).t("line")),
            Err(why) => Err(why.t("line")),
        };
        Heard { label, answer }
    }) }).collect();
    asked.into_iter().filter_map(|h| h.join().ok()).collect()
}
/// A task as a person names it, its machine first: its key there (`vm-b:WEB-108`), or its id.
pub fn name(label: &str, t: &Obj) -> String {
    let n = t.s("id").rsplit('/').next().filter(|n| !n.is_empty() && n.bytes().all(|b| b.is_ascii_digit())).unwrap_or("");
    format!("{label}:{}", if t.b("key") && !n.is_empty() { format!("{}-{n}", t.s("key")) } else { t.t("id") })
}
/// The line that names a machine that did not answer, and why.
pub fn silent(label: &str, why: &str) -> String { unanswered(label, &json!({ "line": why })) }
