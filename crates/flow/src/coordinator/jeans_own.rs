//! What only Jean can give on a task, read from the task's state (never from a message's words): a yes the board refuses
//! a coordinator (a risky task whose risk review does not let it, a task stopped at its tokens, a plan or a pick that waits
//! for Jean, a task whose autopilot retries are used), and how Jean gives it (`means`: the key of the board, or the
//! command typed in Jean's own terminal, docs/who-speaks.md). The guard on a coordinator's messages (ask_guard.rs) never
//! holds back a sentence that asks Jean for one of these (`only_jean`), nor the answer to what Jean asked in the same turn
//! (`answers`).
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
/// The tasks a text names, by their id (`DEMO-118` or `repo/118`), as the board can find them.
fn named(text: &str) -> Vec<Task> {
    crate::re!(r"\b[A-Za-z][A-Za-z0-9]{1,5}-\d+\b|\b[\w.-]+/\d+\b").find_iter(text).filter_map(|m| find(m.as_str()).or_else(|_| find(&m.as_str().to_uppercase())).ok()).collect()
}
/// This sentence of the message asks only about tasks Jean alone can act on now: the tasks it names, or, when it names
/// none, every task the message names. One ordinary task among them and it is the coordinator's to do.
pub fn only_jean(sentence: &str, message: &str) -> bool {
    let own = named(sentence);
    let tasks = if own.is_empty() { named(message) } else { own };
    !tasks.is_empty() && tasks.iter().all(|t| why(t).is_some())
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
/// Jean's own words that start the turn this conversation ends with: None when the turn was started by the board.
fn prompt(file: &Path) -> Option<String> {
    let rows = crate::agents::read_turn::tail_lines(file, crate::agents::read_turn::TAIL).ok()?;
    let p = rows.iter().filter(|e| !e.b("isSidechain") && !e.b("isMeta") && e.s("type") == "user").filter_map(|e| {
        let c = e.at("message").at("content");
        c.as_str().map(String::from).or_else(|| c.as_array().filter(|a| a.iter().any(|b| b.s("type") == "text")).map(|a| a.iter().filter(|b| b.s("type") == "text").map(|b| b.t("text")).collect::<Vec<_>>().join("\n")))
    }).filter(|p| !p.trim_start().starts_with("Stop hook feedback:")).next_back()?; // the hook's word back is no new turn
    (!p.trim_start().to_lowercase().starts_with(&super::task_news::WORDS.to_lowercase())).then_some(p)
}
/// The actions of the board a text names: approve, retry, send back, finish, pick, tell.
fn actions(text: &str) -> Vec<&'static str> {
    let t = text.to_lowercase().replace('’', "'");
    [("approve", crate::re!(r"approu?v|\bvalid|fusionn|\bmerg|\baccept")), ("retry", crate::re!(r"relanc|\bretry|r[ée]essa|\bcontinu|carry on")),
     ("review", crate::re!(r"renvo|send (?:it |this )?back|\breview\b|\bfix\b")), ("finish", crate::re!(r"termin|\bfinish|\bfinir|tel quel|as it is")),
     ("pick", crate::re!(r"\bpick|choisi|\bgarde|\bkeep")), ("tell", crate::re!(r"\btell\b|transmet"))]
        .into_iter().filter(|(_, r)| r.is_match(&t)).map(|(a, _)| a).collect()
}
/// This message answers what Jean asked in the turn: Jean asked how to do an action of the board ("donne-moi la commande
/// pour approve", "how do I approve"), and every ask of the message is for that action (the action its sentence names, or
/// the one of the command it points at) and on the tasks Jean named, if Jean named any. Never held back.
pub fn answers(file: &Path, message: &str) -> bool {
    let Some(p) = prompt(file) else { return false };
    if !asks_how(&p) { return false; }
    let (wanted, theirs) = (actions(&p), named(&p).into_iter().map(|t| t.t("id")).collect::<Vec<_>>());
    let all = super::ask_guard::asks_all(message);
    !all.is_empty() && all.iter().all(|s| {
        let acts = if actions(s).is_empty() { actions(message) } else { actions(s) };
        let tasks = { let own = named(s); if own.is_empty() { named(message) } else { own } };
        acts.iter().all(|a| wanted.contains(a)) && (theirs.is_empty() || tasks.iter().all(|t| theirs.contains(&t.t("id"))))
    })
}
/// Jean's words ask how to do an action of the board: a command, a key or the way, and the action named. Neither the
/// board's own words ("Board: …") nor the Stop hook's word back are Jean's (`prompt` passes over them).
pub fn asks_how(prompt: &str) -> bool {
    let p = prompt.trim_start().to_lowercase().replace('’', "'");
    if actions(&p).is_empty() { return false; }
    crate::re!(r"\bdonne[sz]?(?:[- ]?(?:moi|nous))?\b[^.?!]*\b(?:commande|touche|moyen|raccourci)|\b(?:quelle|la) (?:commande|touche)\b|\bcomment (?:je |j'|on |puis-je |peux-tu |dois-je )?(?:peux |dois |vais |fais |fait )?(?:pour )?(?:l'|la |le |les )?(?:approuv|valid|fusionn|merg|relanc|renvo|termin|choisi)|\b(?:how (?:do|can|should|would) (?:i|we)|give me the (?:command|key)|(?:what|which) (?:command|key))\b|\bno way to\b|\bi (?:cannot|can't|can not) (?:approve|merge)").is_match(&p)
}
