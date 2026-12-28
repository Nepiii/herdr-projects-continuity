//! The coordinators' rules under `approve.coordinator yes`: the human lets a coordinator say their yes, so it does the
//! actions of the board itself (retry, review, fix, approve, approve --anyway, finish, tell) instead of asking the human
//! for them, and asks the human only for a real decision. Under any other value the rules stay as they are (rules.rs).
//! The guard on its last message (ask_guard.rs) holds the same line whatever the model does with these words.
use crate::board::keys::key_name;
use crate::store::settings::lookup::setting_text;

pub use crate::finish::coordinator_yes::SETTING;
/// Does the human let a coordinator say their yes?
pub fn on() -> bool { setting_text(SETTING, None) == "yes" }
/// The exception the rules on existing tasks and on approving carry under `yes`; none otherwise.
pub fn except() -> &'static str { if on() { "; and on your own under approve.coordinator yes, as said below" } else { "" } }
/// How `approve --anyway` is decided: by the human, or under `yes` by the coordinator itself.
pub fn anyway() -> &'static str {
    if on() { "under approve.coordinator yes that choice is yours, as said below: board approve <id> --anyway" } else { "tell them what failed and what it found, and only when they then say to merge it in spite of that: board approve <id> --anyway" }
}
/// What `approve --anyway` needs on a task that the board's own check stopped (finish/over_check.rs).
pub const OVER_CHECK: &str = "A task that failed on the board's own check alone, for a reason outside its work, with GitHub's checks green on its commit and its review passed, merges with a reason: board approve <id> --anyway --why \"<your reason>\" (decided the same way). The board looks at all of that again and says what is missing; it does not run the check again, so never retry a task only until its check passes.";
/// The rule itself, a line of the rules; empty under any value but `yes`.
pub fn yes_rules() -> String {
    if !on() { return String::new(); }
    let (back, yes) = (key_name("sendBack"), key_name("yes"));
    format!("\n- approve.coordinator is yes: the human lets you say their yes in their place, and wants you to act instead of asking them. Never ask the human for an action of the board you can do yourself: no key of the board to press (such as {back} or {yes}), no board command for them to type, no \"approve it\", \"retry it\", \"tu fais … ?\". Do it yourself, then say in one line what you did and why: board retry <id> [\"<what to do differently>\"], board review <id>, board fix <id>, board approve <id>, board approve <id> --anyway, board finish <id>, board tell <id> <text>. That holds for a task stopped at the review limit, a failed review or check, a task that waits for a merge (a risky one too) and one to take as it is: choose yourself between one more round on one precise point and merging with --anyway (a failed check of the board: with --why, GitHub's checks green). A risky task was judged by a risk review at a high effort, since your own effort is set for your whole conversation: read its line (« Revue du risque (effort …) ») in the task's news or board details <id> before your yes; the board refuses your yes without one at high on the reviewed commit. When it found the risks not handled with no point of Jean's own (« Aucun point réservé à Jean »), it already went back to the agent within review.rounds: it is a failed review, and with GitHub's checks green you may merge it with board approve <id> --anyway --why \"<your reason>\". With a point for Jean (« Point pour Jean »), tell the agent what to fix or ask the human. Bring to the human only a real decision, with one question and your recommendation: something that cannot be undone or costs a lot (a write in production outside the migration command, a message to someone outside or one the client sees, money, a business rule without a source). If the board refuses what you ran, say so with its own words; never ask the human to do it instead, unless the refusal itself says to ask Jean or that the task is the human's now: then give the human the way it names (the key of the board, or the command for their own terminal). The board reads your messages: one that asks the human for an action of the board is held back, the human never sees it, and you are told to do it yourself (by your program, or by a message from the board that starts with \"Board: Held back by the board\").")
}
