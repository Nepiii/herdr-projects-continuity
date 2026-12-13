//! What only Jean can give on a task, read from the task's state (never from a message's words): a yes the board refuses
//! a coordinator (a risky task whose risk review does not let it, a task stopped at its tokens, a plan or a pick that waits
//! for Jean, a task whose autopilot retries are used), and how Jean gives it (`means`: the key of the board, or the
//! command typed in Jean's own terminal, docs/who-speaks.md). The guard on a coordinator's messages (ask_guard.rs) never
//! holds back a message that asks Jean for one of these, nor the answer to what Jean asked in the same turn (`asked`).
use crate::board::keys::key_name;
use crate::json::*;
use crate::store::tasks::{find, Task};
use std::path::Path;

/// Why only Jean can act on this task now, read from its state: None when a coordinator under `approve.coordinator yes`
/// may do it itself.
pub fn why(t: &Task) -> Option<&'static str> {
    if t.b("archivedAt") { return None; }
    if t.s("stage") == "approval" && !crate::risk_class::ordinary(t) && crate::finish::risk_review::refusal(t).is_some() { return Some("risk"); }
    if crate::limits::budget::stopped(t) { return Some("limits"); }
    if crate::actions::plan::approvable(t) { return Some("plan"); }
    if t.s("stage") == "pick" { return Some("pick"); }
    if retries_used(t) { return Some("autopilot"); }
    None
}
/// A task this message names (by its id, `DEMO-118` or `repo/118`) that only Jean can act on now.
pub fn named_in(message: &str) -> Option<(Task, &'static str)> {
    crate::re!(r"\b[A-Za-z][A-Za-z0-9]{1,5}-\d+\b|\b[\w.-]+/\d+\b").find_iter(message)
        .filter_map(|m| find(m.as_str()).ok())
        .find_map(|t| why(&t).map(|w| (t, w)))
}
/// How Jean gives it: the key of the board on the task, or the command typed in a terminal of Jean's own.
pub fn means(t: &Task, why: &str) -> String {
    let (id, yes, back) = (t.s("id"), key_name("yes"), key_name("sendBack"));
    let (key, command) = match why {
        "pick" => (format!("{yes} on the attempt Jean keeps"), format!("herdr-projects pick {id} <letter>")),
        "limits" => (format!("{yes} takes it as it is, {back} carries on"), format!("herdr-projects finish {id}, or herdr-projects retry {id}")),
        "autopilot" => (format!("{yes} or {back}"), format!("herdr-projects retry {id}")),
        _ => (format!("{yes} (Approve)"), format!("herdr-projects approve {id}")),
    };
    format!("Jean gives it on the board, {key} on {id}, or by typing {command} in a terminal of Jean's own: one that is no agent's session (not a shell of Claude Code or Codex, nor a command run without a terminal), else the board takes it as a session's and refuses it")
}
/// The autopilot of a coordinator that looks after this task used its retries of it: the task is the human's now.
fn retries_used(t: &Task) -> bool {
    use crate::autopilot::{all, record};
    let socket = crate::herdr::cli::current_socket();
    let repo = if t.b("repo") { t.t("repo") } else { t.s("id").split('/').next().unwrap_or("").to_string() };
    let id = t.s("id");
    [super::co::Co::project(&socket, &repo), super::co::Co::machine(&socket), super::co::Co::top(&socket)].iter().any(|co| {
        let ap = record::get(co);
        let n = all::retries(&ap, id);
        ap.b("on") && (all::spent(&ap, id) || (n > 0 && n >= record::count(co, "autopilot.retries")))
    })
}
/// In the turn this conversation ends with, Jean's own words asked for a command, a key or the way to do something on
/// the board ("donne-moi la commande", "how do I approve"): the answer gives it, and is never held back.
pub fn asked(file: &Path) -> bool {
    let Ok(rows) = crate::agents::read_turn::tail_lines(file, crate::agents::read_turn::TAIL) else { return false };
    let prompt = rows.iter().filter(|e| !e.b("isSidechain") && !e.b("isMeta") && e.s("type") == "user").filter_map(|e| {
        let c = e.at("message").at("content");
        c.as_str().map(String::from).or_else(|| c.as_array().filter(|a| a.iter().any(|b| b.s("type") == "text")).map(|a| a.iter().filter(|b| b.s("type") == "text").map(|b| b.t("text")).collect::<Vec<_>>().join("\n")))
    }).filter(|p| !p.trim_start().starts_with("Stop hook feedback:")).next_back(); // the hook's word back is no new turn
    prompt.is_some_and(|p| asks_how(&p))
}
/// Jean's words ask for a command, a key or the way to do it. Neither the board's own words ("Board: …") nor the Stop
/// hook's word back are Jean's (that one is passed over by `asked`).
pub fn asks_how(prompt: &str) -> bool {
    let p = prompt.trim_start().to_lowercase().replace('’', "'");
    if p.starts_with(super::task_news::WORDS.to_lowercase().as_str()) { return false; }
    crate::re!(r"\bdonne[sz]?(?:[- ]?(?:moi|nous))?\b[^.?!]*\b(?:commande|touche|moyen|raccourci)|\b(?:quelle|la) (?:commande|touche)\b[^.?!]*\?|\bcomment (?:je |j'|on |puis-je |peux-tu |dois-je )?(?:peux |dois |vais |fais |fait )?(?:pour )?(?:l'|la |le )?(?:approuv|valid|fusionn|merg|relanc|renvoi|termin|choisi|fai)|\b(?:how (?:do|can|should|would) (?:i|we)|give me the (?:command|key)|(?:what|which) (?:command|key))\b|\bno way to\b|\bi (?:cannot|can't|can not) (?:approve|merge|do)").is_match(&p)
}
