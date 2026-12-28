//! A chat at rest: its agent answered and asks nothing, so nobody is told, and the conversation stays open until the
//! human ends it (docs/chat.md). On the task it is the stage `asks` with the kind `rest`, which only the board gives (an
//! agent cannot report it). A chat waits for the human only on a question its last line asks, or on what its agent or
//! the board declared. A chat saved as a question by an older version is read as it is now.
use crate::json::*;

pub const KIND: &str = "rest";
/// The row of a chat at rest whose agent shows a dialog of its own (a permission prompt).
pub const DIALOG: &str = "Its agent shows a dialog: open it and answer";
/// Is this task, or its row, a conversation at rest?
pub fn at_rest(t: &Obj) -> bool { t.s("stage") == "asks" && t.s("kind") == KIND }
/// A message that asks something: its last line ends with a question mark (a chat's turn end keeps its last line as the
/// task's words; an agent's last message is its `said`).
pub fn asks_in_words(msg: &str) -> bool { msg.trim_end_matches(|c: char| c.is_whitespace() || "*_)»\"'".contains(c)).ends_with('?') }
/// A turn of the chat ended with no wait of its own: it asks what its last line asks, or it rests. What an earlier turn
/// waited for is over.
pub fn turn_over(t: &mut Obj, said: &str) {
    t.put("stage", "asks");
    t.put("kind", if asks_in_words(said) { "question" } else { KIND });
    if t.at("blocked").b("at") { t.del("blocked"); }
    for k in ["question", "suggest", "leftToYou"] { t.del(k); }
    if t.at("silentCo").s("stage") == "asks" { t.del("silentCo"); }
}
/// A chat kept as a question though its words ask nothing, and neither its agent nor the board declared a wait.
fn asks_nothing(t: &Obj) -> bool {
    if t.s("stage") != "asks" || !t.b("chatRun") || !["", "question"].contains(&t.s("kind")) || asks_in_words(t.s("msg")) { return false; }
    let declared = |k: &str| t.at(k).is_object() && t.at(k).at("msg") == t.at("msg");
    !(declared("blocked") || declared("question") || t.b("selfBlocked") || t.at("blocked").s("motif").starts_with("limite-") || t.at("dropped").is_object() || t.at("failure").is_object())
}
/// herdr was read (`last`): a dialog on the screen of a chat at rest is a question until it is gone. Its turn's start may
/// never have been seen, so the task still stood at rest.
pub fn seen(t: &mut Obj) {
    if at_rest(t) && t.at("last").s("status") == "blocked" { t.put("kind", "question"); } else { *t = moved_on_read(std::mem::take(t)); }
}
/// Is that dialog all it waits for?
pub fn dialog(t: &Obj) -> bool { t.at("last").s("status") == "blocked" && asks_nothing(t) }
/// A chat that asks nothing is at rest: one saved before there was a rest (every stop of it was a question), or one
/// whose dialog is gone. Done when it is read, and written with the next change to it.
pub fn moved_on_read(mut t: Obj) -> Obj {
    if !asks_nothing(&t) || dialog(&t) { return t; }
    let msg = t.t("msg");
    turn_over(&mut t, &msg);
    t
}
