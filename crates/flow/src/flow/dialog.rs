//! An agent's own interactive window (a question with choices, a confirmation, a permission), told apart from a real
//! login prompt. herdr takes no text while one is open ("agent … is blocked and requires interactive input"): a task
//! that asks you, and whose window is no login, is asking a question (even one it filed as `acces`); your answer
//! closes that window (Esc) and then goes in. A login prompt stays open for you.
use crate::agents::start_failed::login_screen;
use crate::herdr::api::read_screen;
use crate::json::*;
use crate::store::tasks::{update_wait, Change, Task};

/// The key that closes an agent's window without choosing in it.
const CLOSE: &str = "esc";

/// Words that ask for a secret or an access (a token, a password, credentials, a login, an access): only you give that.
pub fn asks_access(text: &str) -> bool {
    login_screen(text) || crate::re!(r"(?i)\b(?:tokens?|jetons?|api[ _-]?keys?|passwords?|passphrases?|mots? de passe|identifiants?|credentials?|secrets?|cl[ée]s? d'api|access|acc[eè]s|log ?in|sign ?in|connexion|se connecter|authenticat\w*|authentifi\w*)\b").is_match(text)
}

/// The window on an agent's screen asks for a login, a secret or an access: the window alone, never the conversation
/// above it, whose words (a token, an access, a secret it talked of) say nothing of what the window asks.
/// An ordinary permission of the agent's program (an edit, a command, a read) asks no secret, whatever its own diff,
/// command or file names say: only the question the agent itself put asks for one.
pub fn screen_asks_access(screen: &str) -> bool { let w = window_of(screen); !permission(&w) && asks_access(&w) }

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

/// The window herdr shows in the task's pane: None (none open), Some(true) one that asks for a login, a secret or an
/// access, Some(false) any other (a choice, a confirmation, an ordinary permission).
pub fn open(t: &Task) -> Option<bool> {
    let pane = t.at("link").s("pane");
    if pane.is_empty() { return None; }
    let h = super::task::h(t);
    let a = h.agent_get(pane).ok().flatten()?;
    (a.s("agent_status") == "blocked").then(|| screen_asks_access(&read_screen(&h, pane, Some("blocked"), 40)))
}

/// It asks you for a login: only you can give that.
pub fn login(t: &Task) -> bool { t.s("stage") == "asks" && t.s("kind") == "auth" }

/// It asks you a question: never a permission or an approval, which only you give.
pub fn question(t: &Task) -> bool { t.s("stage") == "asks" && (!t.b("kind") || t.s("kind") == "question") }

/// A task that says it needs a login while its pane shows a window that is none, and whose report asks for no secret
/// or access either: it asks you a question.
pub fn settle(t: &Task) -> Task {
    let said = [t.s("msg"), t.at("question").s("text"), t.at("blocked").s("msg")].join("\n");
    if !login(t) || asks_access(&said) || open(t) != Some(false) { return t.clone(); }
    update_wait(t.s("id"), 10000, |t| Ok(if login(t) { t.put("kind", "question"); Change::Write } else { Change::Keep })).unwrap_or_else(|_| t.clone())
}

/// Close the window of an agent that asks you, unless it is a login prompt. True when no window is left open.
pub fn close(t: &Task) -> bool {
    match open(t) {
        None => true,
        Some(true) => false,
        Some(false) => {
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
