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
/// The same test as herdr's `needs you` label (flow/sidebar_entry.rs): it waits for the human, under needs you (a
/// merge's yes, ready to approve, is the task news' to tell).
pub fn waits_for_you(t: &Obj, now: i64) -> bool {
    let row = crate::shown::states::as_row(t);
    let activity = crate::flow::sidebar_stage::stage_of(&row, now).activity;
    waits_for(t, activity) == JEAN && crate::shown::states::group_of(&row) == "needs you"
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
/// One wait in the message: `PRJ-3 (Login) has waited for the human for 5m: « … ». Its agent recommends: … .`
pub fn item_of(t: &Obj, waited: i64) -> String {
    let rec = suggestion_of(t);
    let rec = if rec.is_empty() { "Its agent gave no recommendation.".to_string() } else { format!("Its agent recommends: {rec}") };
    format!("{} has waited for the human for {}: « {} ». {rec}", name_of(t), crate::shown::words::age(waited), question_of(t))
}
/// What the coordinator may do with them, by `approve.coordinator`.
fn may() -> &'static str {
    if crate::store::settings::lookup::setting_text(crate::finish::coordinator_yes::SETTING, None) == "yes" {
        "approve.coordinator is yes: answer yourself each one whose answer is yours to give under your rules (board tell <id> \"<answer>\") and say in one line what you answered; leave a real decision of the human's: it stands first in their needs you."
    } else {
        "approve.coordinator is not yes: answer none of them; they stand first in the human's needs you, and name them first the next time you speak to them."
    }
}
/// The message, every wait of one pass in it: one sentence for one, a line each for several.
pub fn words_of(items: &[String]) -> String {
    match items { [one] => format!("{WORDS} {one} {}", may()), _ => format!("{WORDS} {} tasks have waited for the human:\n{}\n{}", items.len(), items.iter().map(|i| format!("- {i}")).collect::<Vec<_>>().join("\n"), may()) }
}
/// Is this task this herdr session's to tell (its pane is in it; one with no pane is the session the keeper runs in)?
fn ours(t: &Obj, socket: &str) -> bool {
    let s = t.at("link").s("socket");
    if s.is_empty() { same_socket(socket, &current_socket()) } else { same_socket(s, socket) }
}
/// The keeper's pass, over the tasks as the board shows them (attempts included): every wait due, in one message, so
/// that waits from before this version (or a keeper that was off) come as one turn of the coordinator, not one each.
pub fn pass(socket: &str, tasks: &[Obj], now: i64) {
    let wait = after();
    if wait <= 0 { return; }
    let due: Vec<(&Obj, i64)> = tasks.iter().filter(|t| !t.b("host") && !t.b("archivedAt") && ours(t, socket) && waits_for_you(t, now))
        .map(|t| (t, since(t))).filter(|(t, at)| *at > 0 && now - at >= wait && t.i("escalated") != *at).collect();
    if due.is_empty() { return; }
    let co = Co::top(socket);
    // No coordinator can run here (coordinator.agent none): nobody to tell; the tasks still stand in needs you. Where
    // herdr cannot be found from here the words would wait unsent in its queue: the keeper that finds it tells.
    if !crate::herdr::cli::found() || !startable(&co, &crate::coordinator::state::get(&co).unwrap_or_default()) { return; }
    let text = words_of(&due.iter().map(|(t, at)| item_of(t, now - at)).collect::<Vec<_>>());
    if queue(&co, &text).is_err() { return; }
    for (t, at) in due { let _ = update(t.s("id"), |x| { x.put("escalated", at); Ok(Change::Write) }); }
}
/// Into its queue as the board's words (not the human's: its `last` stays theirs), its program started if need be.
fn queue(co: &Co, text: &str) -> crate::err::Res<()> {
    crate::coordinator::state::change(co, |c| {
        let mut q = c.arr("queue").to_vec();
        q.push(json!({ "id": crate::util::uuid(), "text": text, "said": text, "escalation": true, "at": crate::clock::now() }));
        c.put("queue", q); c.put("error", ""); c.put("stopped", false);
        true
    })?;
    crate::coordinator::requests::kick(co);
    Ok(())
}
