//! Who a task waits for, for herdr's sidebar: the `waiting` token on the task's pane, beside `activity`. `jean`: a real
//! question or decision of the human's (a conversation's stop too); `coordinator`: what a coordinator may settle;
//! `board`: something runs without the agent (what `activity` names); none otherwise. `jean` is also the one test of
//! "this task waits for the human" for herdr's state labels (flow/sidebar.rs) and the escalation (escalate.rs). Each answer follows the board's own rule on who may act
//! (finish/coordinator_yes.rs, finish/review_limit.rs, limits/budget.rs, actions/closing.rs). The token's contract, for
//! a sidebar plugin that draws it: docs/sidebar.md.
use crate::finish::coordinator_yes::SETTING;
use crate::json::*;
use crate::store::settings::lookup::setting_text;

/// The values of `waiting`. Empty: it waits for nobody (at work, waiting on others, at rest with no report).
pub mod waiting {
    /// A real question or decision of the human's.
    pub const JEAN: &str = "jean";
    /// One a coordinator may settle: under `approve.coordinator yes` a merge's yes, a failed review and the review
    /// limit; whatever it says, a failure to send back and a dropped task to end.
    pub const COORDINATOR: &str = "coordinator";
    /// The board itself is on it: `activity` says what runs.
    pub const BOARD: &str = "board";
}
use waiting::{BOARD, COORDINATOR, JEAN};

/// The human's, or a coordinator's under `approve.coordinator yes`.
fn yours_or_its() -> &'static str { if setting_text(SETTING, None) == "yes" { COORDINATOR } else { JEAN } }
/// Its agent's own `blocked` report is the wait it is in now: an agent's report has `at` (the board's motifs have none),
/// and the task still shows its words (a later turn's last message replaced them).
fn own_report(t: &Obj) -> bool { t.at("blocked").b("at") && t.at("blocked").s("msg") == t.s("msg") }
/// A message that asks something: its last line ends with a question mark (a chat's turn end keeps its last line as the
/// task's words; an agent's last message is its `said`).
pub fn asks_in_words(msg: &str) -> bool { msg.trim_end_matches(|c: char| c.is_whitespace() || "*_)»\"'".contains(c)).ends_with('?') }

/// `t`: the task as the board shows it (its own fields, with `state` and `kind`). `activity`: what runs on it without
/// its agent (flow/sidebar_stage.rs).
pub fn waits_for(t: &Obj, activity: &str) -> &'static str {
    if t.b("archivedAt") { return ""; }
    if !activity.is_empty() { return BOARD; }
    if !["blocked", "error"].contains(&t.s("state")) { return ""; }
    // Stops only the board sets, before any report: the review limit (yours, or a coordinator's under the setting)
    // and the token limit (yours alone).
    if crate::finish::review_limit::stopped(t) { return yours_or_its(); }
    if t.at("blocked").s("motif") == crate::limits::budget::MOTIF || (t.s("stage") == "stopped" && t.at("limitStop").s("what") == "tokens") { return JEAN; }
    if crate::shown::states::limited(t) { return ""; } // its provider's limit: it carries on by itself after the reset
    match t.s("stage") {
        "plan" | "pick" | "reviewneeds" => JEAN,
        "approval" => yours_or_its(),
        "failed" if t.at("failure").b("auth") => JEAN,
        "failed" | "nosummary" => COORDINATOR,
        "stopped" if t.b("limitStop") => COORDINATOR,
        // A dropped task waits for someone to end it: a coordinator may (actions/closing.rs).
        "asks" if t.at("dropped").is_object() => COORDINATOR,
        "asks" if t.s("kind") == "other" => "",
        "asks" if own_report(t) => JEAN,
        // A conversation waits for you at each of its stops: its next message is yours (docs/chat.md).
        "asks" if crate::chat_only::is_chat(t) || t.at("chat").is_object() => JEAN,
        // A failure the board stopped on (a conflict with main its agent could not resolve): to send back.
        "asks" if t.at("failure").is_object() => COORDINATOR,
        "asks" => JEAN,
        // Its agent waits in a dialog of its own (a permission prompt): only you answer it.
        "working" if t.s("kind") == "permission" || t.b("plain") => JEAN,
        // Its agent's turn ended on a question, with no report (state.rs: at_rest): it waits for your answer.
        "working" if t.s("state") == "blocked" && t.s("kind") == "question" => JEAN,
        _ => "",
    }
}
