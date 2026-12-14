//! A task that has waited for the human's answer for `needsYou.escalateAfter` (5 minutes) is told to this machine's
//! coordinator (the top-level one of the task's herdr session), once per wait: its id, its question in one line and its
//! agent's recommendation. The coordinator answers it itself where `approve.coordinator yes` lets it; otherwise the task
//! stands first in needs you until it is answered (`first_in_line`). "Waits for the human" is the one test herdr's
//! sidebar shows in red: flow/sidebar_waits.rs (`jean`). Run by the keeper's tick, board open or closed, on every
//! machine for its own tasks; a chat-only task too. docs/waiting-for-you.md.
use crate::coordinator::co::Co;
use crate::coordinator::task_news::{name_of, startable, WORDS};
use crate::flow::sidebar_waits::{waits_for, waiting::JEAN};
use crate::herdr::cli::{current_socket, same_socket};
use crate::json::*;
use crate::store::tasks::{one_line, update, Change};

pub const SETTING: &str = "needsYou.escalateAfter";
/// How long a task waits for the human before its coordinator hears of it; 0: never (`none`).
pub fn after() -> i64 { crate::store::settings::values::ms(crate::store::settings::lookup::setting(SETTING, None).as_str().unwrap_or("")) }
/// Since when it waits: the stop it is in (a new stage), its agent's own report, or its agent's rest on a question.
pub fn since(t: &Obj) -> i64 {
    let rest = if t.s("stage") == "working" { crate::state::rest_since(t) } else { 0 };
    t.i("at").max(t.at("blocked").i("at")).max(rest)
}
/// `t`: a task as the board shows it. Does it wait for the human's answer now?
pub fn waits_for_you(t: &Obj, now: i64) -> bool {
    let activity = crate::flow::sidebar_stage::stage_of(&crate::shown::states::as_row(t), now).activity;
    waits_for(t, activity) == JEAN
}
/// Told to its coordinator for this wait, and still not answered: it stands first in needs you.
pub fn first_in_line(r: &Obj) -> bool { r.i("escalated") > 0 && r.i("escalated") == since(r) && crate::shown::states::group_of(r) == "needs you" }
/// Its question in one line: the one it asked in this wait, else the words its row shows.
fn question_of(t: &Obj) -> String {
    let q = t.at("question");
    let text = if q.b("text") && q.s("msg") == t.s("msg") { q.t("text") } else { crate::shown::states::as_row(t).t("msg") };
    one_line(&text, 200)
}
/// Its agent's recommendation for this wait (actions/filing.rs keeps it with the words it came with).
fn suggestion_of(t: &Obj) -> String { let s = t.at("suggest"); if s.b("text") && s.s("msg") == t.s("msg") { one_line(s.s("text"), 200) } else { String::new() } }
/// The message: `Board: PRJ-3 (Login) has waited for the human for 5m: « … ». Its agent recommends: … .` and what the
/// coordinator may do with it, by `approve.coordinator`.
pub fn words_of(t: &Obj, waited: i64) -> String {
    let rec = suggestion_of(t);
    let rec = if rec.is_empty() { "Its agent gave no recommendation.".to_string() } else { format!("Its agent recommends: {rec}") };
    let id = crate::store::keys::say_id(t.s("id"), &crate::store::keys::repo_keys());
    let may = if crate::store::settings::lookup::setting_text(crate::finish::coordinator_yes::SETTING, None) == "yes" {
        format!("approve.coordinator is yes: if the answer is yours to give under your rules, give it yourself now (board tell {id} \"<answer>\") and say in one line what you answered; if it is a real decision of the human's, leave it: it stands first in their needs you.")
    } else {
        "approve.coordinator is not yes: do not answer it; it stands first in the human's needs you, and name it first the next time you speak to them.".to_string()
    };
    format!("{WORDS} {} has waited for the human for {}: « {} ». {rec} {may}", name_of(t), crate::shown::words::age(waited), question_of(t))
}
/// Is this task this herdr session's to tell (its pane is in it; one with no pane is the session the keeper runs in)?
fn ours(t: &Obj, socket: &str) -> bool {
    let s = t.at("link").s("socket");
    if s.is_empty() { same_socket(socket, &current_socket()) } else { same_socket(s, socket) }
}
/// The keeper's pass, over the tasks as the board shows them (attempts included).
pub fn pass(socket: &str, tasks: &[Obj], now: i64) {
    let wait = after();
    if wait <= 0 { return; }
    let co = Co::top(socket);
    for t in tasks {
        if t.b("host") || t.b("archivedAt") || !ours(t, socket) || !waits_for_you(t, now) { continue; }
        let at = since(t);
        if at <= 0 || now - at < wait || t.i("escalated") == at { continue; }
        // No coordinator can run here (coordinator.agent none): nobody to tell; the task still stands in needs you.
        // Where herdr cannot be found from here the words would wait unsent in its queue: the keeper that finds it tells.
        if !crate::herdr::cli::found() || !startable(&co, &crate::coordinator::state::get(&co).unwrap_or_default()) { continue; }
        let text = words_of(t, now - at);
        if crate::coordinator::requests::send(&crate::coordinator::state::home(&co), &text, false, "", &co).is_err() { continue; }
        let _ = update(t.s("id"), |x| { x.put("escalated", at); Ok(Change::Write) });
    }
}
