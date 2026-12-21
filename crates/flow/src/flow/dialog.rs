//! An agent's own interactive window (a question with choices, a confirmation, a permission) while it asks you. herdr
//! takes no text while one is open ("agent … is blocked and requires interactive input"): your answer, a retry or a fix
//! closes such a window (Esc), then goes in. Decided by the window's shape alone, never by its words: a task filed as
//! `acces` and a login screen of the program itself stay a login, for you, as before; so does any window in doubt.
use crate::agents::start_failed::login_screen;
use crate::herdr::api::read_screen;
use crate::json::*;
use crate::store::tasks::{update_wait, Change, Task};

/// The key that closes an agent's window without choosing in it.
const CLOSE: &str = "esc";

/// The window at the bottom of the screen is a choice or a confirmation of the agent: numbered options with a
/// selector, or its program's own permission prompt (whatever command it shows); never a login screen of the program.
pub fn screen_is_choice(screen: &str) -> bool {
    let w = window_of(screen);
    permission(&w) || (!login_screen(&w) && crate::re!(r"(?m)^\s*[❯›]\s*1\.\s").is_match(&w))
}

/// The program's own permission prompt: "Do you want to proceed?", "… make this edit to x?", "… create x?", Codex's
/// "Would you like to run the following command?".
pub fn permission(window: &str) -> bool {
    crate::re!(r"(?im)^\s*(?:do you want to (?:proceed|make (?:this|these) edits?|create|allow|run|delete|overwrite|fetch|write|read|apply)\b.*\?|would you like to (?:run|make|apply|allow|proceed)\b.*\?|allow (?:this )?command\?)\s*$").is_match(window)
}

/// The bottom of the screen below the conversation's last line: a line the agent or a tool said (⏺ ● ⎿ ✻ … • >) and
/// the indented lines it wraps onto.
pub fn window_of(screen: &str) -> String {
    let clean = crate::store::failures::strip_ansi(screen);
    let lines: Vec<&str> = clean.lines().collect();
    let said = |l: &str| { let l = l.trim_start(); ["⏺", "●", "⎿", "✻", "✶", "✳", "✢", "✽", "•", "> "].iter().any(|m| l.starts_with(m)) };
    let Some(last) = lines.iter().rposition(|l| said(l)) else { return clean };
    let mut from = last + 1;
    while from < lines.len() && lines[from].starts_with(char::is_whitespace) && !lines[from].trim().is_empty() && !lines[from].trim_start().starts_with('❯') { from += 1; }
    lines[from..].join("\n")
}


/// What herdr shows in the task's pane: None (no window open), Some(true) a choice or a confirmation of the agent,
/// Some(false) any other window (a login screen, one of no known shape).
pub fn open(t: &Task) -> Option<bool> {
    let pane = t.at("link").s("pane");
    if pane.is_empty() { return None; }
    let h = super::task::h(t);
    let a = h.agent_get(pane).ok().flatten()?;
    (a.s("agent_status") == "blocked").then(|| screen_is_choice(&read_screen(&h, pane, Some("blocked"), 40)))
}

/// It asks you for a login: only you can give that.
pub fn login(t: &Task) -> bool { t.s("stage") == "asks" && t.s("kind") == "auth" }

/// Its agent filed this wait as `acces`: a login, a secret or an access, whatever its words.
pub fn filed_acces(t: &Task) -> bool { [t.at("blocked").s("motif"), t.at("question").s("motif")].contains(&"acces") }

/// It asks you a question: never a permission or an approval, which only you give.
pub fn question(t: &Task) -> bool { t.s("stage") == "asks" && (!t.b("kind") || t.s("kind") == "question") }

/// A login wait not filed as `acces`, whose pane shows a choice or a confirmation of the agent: it asks a question.
pub fn settle(t: &Task) -> Task {
    if !login(t) || filed_acces(t) || open(t) != Some(true) { return t.clone(); }
    update_wait(t.s("id"), 10000, |t| Ok(if login(t) && !filed_acces(t) { t.put("kind", "question"); Change::Write } else { Change::Keep })).unwrap_or_else(|_| t.clone())
}

/// Close the window of an agent that asks you a question, when it is a choice or a confirmation of its own. A login
/// wait, one filed as `acces`, a login screen and a window in doubt stay open. True when no window is left open.
pub fn close(t: &Task) -> bool {
    match open(t) {
        None => true,
        Some(false) => false,
        Some(true) if login(t) || filed_acces(t) => false,
        Some(true) => {
            let (h, pane) = (super::task::h(t), t.at("link").s("pane"));
            if h.agent_keys(pane, &[CLOSE]).is_err() { return false; }
            // herdr sees the window go a moment later.
            for _ in 0..20 {
                if h.agent_get(pane).ok().flatten().map(|a| a.s("agent_status") != "blocked").unwrap_or(true) { return true; }
                crate::clock::pause(100);
            }
            false
        }
    }
}
