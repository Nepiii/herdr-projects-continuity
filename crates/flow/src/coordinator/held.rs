//! The board's own half of the guard on a coordinator's messages (ask_guard.rs), for every program and for a
//! coordinator started before the guard was: under `approve.coordinator yes`, what the board shows of a coordinator
//! (look.rs: its last message, its conversation, its row, `coordinator status`) leaves out every message of it that asks
//! the human for an action of the board, and the Stop hook's own word back to it; and when such a message ended its turn,
//! the board types the order to do it itself into its chat (`tick`, run by the pump's tick), at most MOST times in a row.
use super::ask_guard::{held_back, words};
use super::co::Co;
use super::state::{change, home};
use crate::agents::talk::Said;
use crate::json::*;

/// Turns in a row the board sends back by itself; past them the message stays held back, and the board says so.
pub const MOST: i64 = 3;
/// The start of the Stop hook's word back, as Claude Code keeps it in the conversation.
const FEEDBACK: &str = "Stop hook feedback:";
/// What the board shows in place of a message it held back.
pub const NOTE: &str = "Held back by the board: the coordinator asked you for an action of the board, which it does itself under approve.coordinator yes. The board told it so.";

/// Is this coordinator message held back from the human? `yes`: what approve.coordinator says.
pub fn hidden(text: &str, yes: bool) -> bool { yes && held_back(text).is_some() }
/// The Stop hook's word back to it, as its conversation keeps it: never shown as the human's.
pub fn feedback(text: &str) -> bool { text.trim_start().starts_with(FEEDBACK) && text.contains(super::ask_guard::HELD) }
/// Its conversation as the human sees it: without what was held back. Whether its newest message was. `through`: its
/// newest message is let through by the safety net (ask_guard.rs `let_through`), whatever its words.
pub fn shown(talk: Vec<Said>, yes: bool, through: bool) -> (Vec<Said>, bool) {
    if !yes { return (talk, false); }
    let newest = talk.iter().rposition(|m| !m.you && !feedback(&m.text));
    let last = !through && newest.map(|i| hidden(&talk[i].text, true)).unwrap_or(false);
    (talk.into_iter().enumerate().filter(|(i, m)| !(m.you && feedback(&m.text)) && !(!m.you && hidden(&m.text, true) && !(through && Some(*i) == newest))).map(|(_, m)| m).collect(), last)
}
/// A finished turn of the coordinator `c` (its state) ended on a held message: the order to do it itself goes into its
/// chat, once per turn, at most MOST turns in a row. `turn`: (its id, what it said, finished).
pub fn tick(co: &Co, c: &Obj, turn: Option<(String, String, bool)>, yes: bool) {
    let Some((id, said, true)) = turn else { return };
    // Stopped stays stopped, and a stop, restart or new start the human asked for goes first: only the human starts it.
    if c.b("stopped") || c.b("want") { return; }
    if id.is_empty() { return; }
    let held = c.at("held");
    let Some(sentence) = held_back(&said).filter(|_| yes) else {
        if held.is_object() { let _ = change(co, |c| { c.put("held", Value::Null); true }); } // it passed: the count starts again
        return;
    };
    if held.s("id") == id { return; }
    let n = held.i("n") + 1;
    let text = order_text(&sentence);
    let send = n <= MOST;
    let _ = change(co, |c| {
        if c.at("held").s("id") == id || c.b("stopped") || c.b("want") { return false; }
        c.put("held", json!({ "id": id, "n": n }));
        if send { let mut q = c.arr("queue").to_vec(); q.push(json!({ "id": crate::util::uuid(), "text": text, "said": text, "held": true, "at": crate::clock::now() })); c.put("queue", q); }
        true
    });
    if send { super::requests::kick(co); }
}
/// What the board types in: shown in the chat under the board's name.
pub fn order_text(_sentence: &str) -> String { format!("{} {}", super::task_news::WORDS, words(None)) }
/// The coordinator's last turn, read from its conversation: (its id, what it said, finished).
pub fn last_turn(co: &Co, c: &Obj) -> Option<(String, String, bool)> {
    let run = c.o("run")?;
    let k = run.t("kind");
    let session = super::pump::active(co, c)?;
    let file = crate::agents::adapter::transcript(&k, &session, &home(co))?;
    let t = crate::agents::installed::read_turn_of(&k, Some(&file), "", &home(co), false)?;
    // A message the hook let through after a board command (ask_guard.rs `let_through`) is not held by the board either.
    let said = if held_back(&t.said).is_some() && (super::ask_guard::let_through(&file) || super::jeans_own::answers(&file, &t.said)) { String::new() } else { t.said };
    Some((t.id, said, t.finished))
}
