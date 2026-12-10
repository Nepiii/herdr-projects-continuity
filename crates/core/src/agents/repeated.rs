//! The same command failing again and again: a Claude Code agent's Bash command that fails 3 times in a row the same way
//! (the same command, the same `Exit code N`) in one conversation is answered, next to its error, "change d'approche ou
//! signale-toi bloqué". Nothing is refused and nothing stops: the agent reads it and decides. Run by the agent's
//! PostToolUse and PostToolUseFailure hooks (`wait-guard`, wait_guard.rs); the counts are in `failed-commands.json` in
//! the task's temporary folder, and a success of the command starts its count again. docs/no-progress.md.
use super::waited::{open, save};
use crate::json::*;

/// How many failures in a row of one command are answered.
pub const TIMES: i64 = 3;
pub const MESSAGE: &str = "change d'approche ou signale-toi bloqué (herdr-projects report <ta tâche> --state blocked --msg \"<pourquoi>\")";

/// What the hook adds to the agent's context after this call, if anything.
pub fn hook(input: &Value) -> Option<Value> {
    if input.s("tool_name") != "Bash" || input.b("is_interrupt") { return None; }
    let (session, cmd) = (input.s("session_id"), input.at("tool_input").s("command").trim());
    if session.is_empty() || cmd.is_empty() { return None; }
    let event = input.s("hook_event_name");
    let key = format!("{session}\n{cmd}");
    let (mut f, mut counts) = open("failed-commands.json")?;
    if event != "PostToolUseFailure" {
        if counts.remove(&key).is_some() { save(&mut f, counts); }
        return None;
    }
    let why = input.s("error").lines().next().unwrap_or("").trim().to_string();
    let n = if counts.at(&key).s("why") == why { counts.at(&key).i("n") + 1 } else { 1 };
    counts.put(&key, json!({ "why": why, "n": n }));
    save(&mut f, counts);
    if n % TIMES != 0 { return None; }
    let how = if why.is_empty() { String::new() } else { format!(" ({why})") };
    let text = format!("Cette commande a échoué {n} fois de suite de la même façon{how} : {MESSAGE}.");
    Some(json!({ "hookSpecificOutput": { "hookEventName": "PostToolUseFailure", "additionalContext": text } }))
}
