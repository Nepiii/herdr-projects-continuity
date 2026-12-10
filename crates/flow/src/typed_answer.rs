//! Your answer typed into the session of a task that waits for it: a prompt that went into its agent's box while the
//! task waited for you (a question, a plan, a yes to give, a choice) is your answer, recorded as one given on the board
//! (its `answered` line by you, your words in `said-by.jsonl`), unless the board typed it itself, another session sent
//! it (its envelope says so) or the board was typing an answer then. Claude Code's own hook (`prompt-typed`, run on
//! UserPromptSubmit) notes each prompt that goes in; a tool's output never does. The limits are in docs/who-speaks.md.
use crate::actions::blocked;
use crate::clock::{now, pause};
use crate::json::*;
use crate::store::files::lock_free;
use crate::store::marks::token_ok;
use crate::store::measures::requests::{self, By};
use crate::store::said_by::{board_typed, note_prompt, note_yours, prompt_since, Prompt};
use crate::store::tasks::{get, Task};
use std::cell::Cell;

/// How another session's message starts when it is typed into a pane: the workstation's frame (ws-tell, mac-reply)
/// and Claude Code's own for a message from another session.
const ENVELOPES: [&str; 4] = ["┌─ MESSAGE D UNE AUTRE SESSION", "Another Claude session sent a message", "<cross-session-message", "<agent-message"];
/// How long herdr's reading of a new turn waits for the program's hook to note the prompt that started it.
const WAIT_MS: u64 = 1500;
const STEP_MS: u64 = 100;

/// `prompt-typed`, run by the hook the board gives a Claude Code agent at launch: notes the prompt, prints nothing.
pub fn prompt_typed(id: &str, token: &str, input: &Value) {
    let Some(mut t) = get(id) else { return };
    // Started as one of several attempts and chosen since: its prompts are the task's now (turn.rs does the same).
    if t.b("chosen") && t.b("attemptOf") { if let Some(o) = get(t.s("attemptOf")) { t = o; } }
    if input.s("hook_event_name") != "UserPromptSubmit" || !token_ok(t.s("id"), "agent", token, 0) { return; }
    // A side conversation of the agent (its own helper) is not the task's box.
    if t.b("session") && input.b("session_id") && input.s("session_id") != t.s("session") { return; }
    note_prompt(t.s("id"), input.s("prompt"));
}

/// Your words typed into the box, once the board has found them; taken into the change that ends the task's wait.
pub struct Yours { prompt: Prompt, id: String, taken: Cell<bool>, _actor: requests::Said }
/// While the task waits for you: the prompt you typed since it asked, if one went in. Where herdr has just seen a new
/// turn start (`fresh`), its prompt may not be noted yet: it is waited for a moment, for Claude Code alone.
pub fn yours(t: &Task, fresh: bool) -> Option<Yours> {
    let id = t.s("id");
    let open = t.at("measured").at("request");
    if !open.is_object() || t.s("stage") == "working" || t.b("selfBlocked") { return None; }
    let mut waited = 0;
    let prompt = loop {
        if let Some(p) = prompt_since(id, open.i("at")) { break p; }
        if !fresh || t.s("agent") != "claude" || waited >= WAIT_MS { return None; }
        pause(STEP_MS); waited += STEP_MS;
    };
    // The board typing an answer itself (decision.rs holds this lock while it does), or words it typed: not yours.
    if !lock_free(&format!("decision:{id}")) || board_typed(id, &prompt) || ENVELOPES.iter().any(|e| prompt.head.starts_with(e)) { return None; }
    Some(Yours { prompt, id: id.into(), taken: Cell::new(false), _actor: requests::by(By::Jean) })
}
impl Yours {
    /// In the change that ends the wait: the question is answered by you, and your words are noted as yours.
    pub fn take(&self, t: &mut Task) {
        if self.taken.replace(true) { return; }
        if let Some(q) = blocked::active(t) {
            let mut question = q.as_object().cloned().unwrap_or_default();
            question.put("suggest", t.at("suggest").s("text"));
            question.put("answeredAt", now());
            t.put("answeredQuestion", question);
        }
        note_yours(&self.id, &self.prompt);
    }
}
