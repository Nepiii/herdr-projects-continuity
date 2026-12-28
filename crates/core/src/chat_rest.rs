//! A chat at rest: its agent answered and asks nothing, so nobody is told, and the conversation stays open until the
//! human ends it (docs/chat.md). On the task it is the stage `asks` with the kind `rest`, which only the board gives (an
//! agent cannot report it). A chat waits for the human only on a question its last line asks, or on what its agent or
//! the board declared. A chat saved as a question by an older version is read as it is now.
use crate::json::*;

pub const KIND: &str = "rest";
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
/// A chat saved before there was a rest: every stop of it was a question. One whose words ask nothing, with no wait its
/// agent or the board declared, is at rest. Done when it is read, and written with the next change to it.
pub fn moved_on_read(mut t: Obj) -> Obj {
    if t.s("stage") != "asks" || !t.b("chatRun") || !["", "question"].contains(&t.s("kind")) || asks_in_words(t.s("msg")) { return t; }
    let declared = |k: &str| t.at(k).is_object() && t.at(k).at("msg") == t.at("msg");
    if declared("blocked") || declared("question") || t.b("selfBlocked") || t.at("blocked").s("motif").starts_with("limite-") || t.at("dropped").is_object() || t.at("failure").is_object() { return t; }
    let msg = t.t("msg");
    turn_over(&mut t, &msg);
    t
}
