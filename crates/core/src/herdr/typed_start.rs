//! An agent start whose command line herdr already typed in its pane is never typed again. herdr can answer such a start
//! with an error while the program it typed is coming up, on a machine loaded past its cores: a second look at the pane
//! finds the program there and says "agent target pane … is not an available shell", herdr seeing the agent at once
//! (DEMO-142, DEMO-144: the board took it for an agent there before the start and failed) or only later; or its answer is
//! lost. An agent in a pane that held none before the start is the start's own; else the board waits for herdr to see
//! it, a delay made for a loaded machine, instead of failing or typing the line once more (a second program); at the
//! end, it says that the line was typed and what the terminal shows.
use super::cli::{HRes, HerdrError};
use super::Herdr;
use crate::json::*;

/// How long herdr may take to see an agent whose start line was typed: claude on a machine loaded past its cores takes
/// many seconds to come up.
pub const SEEN_WITHIN_MS: i64 = 120_000;
/// How often the pane is looked at meanwhile.
const STEP_MS: u64 = 500;
/// The words of a start that failed after its line was typed: it is never typed again (delegate/launch.rs), and
/// start_failed.rs says so.
pub const TYPED: &str = "start command was typed in its terminal";

/// Does the terminal show `typed` as the last line typed at its prompt, with no prompt after it: the program it starts
/// runs there, or is coming up? Its first 60 characters are looked for with no spaces in either, so that a line a
/// narrow terminal wrapped is found too.
pub fn pending(screen: &str, typed: &str) -> bool {
    let bare = |s: &str| s.chars().filter(|c| !c.is_whitespace()).collect::<String>();
    let head: String = bare(typed).chars().take(60).collect();
    if head.is_empty() { return false; }
    let lines: Vec<String> = screen.lines().map(bare).collect();
    let (mut joined, mut starts) = (String::new(), vec![]);
    for l in &lines { starts.push(joined.len()); joined.push_str(l); }
    let Some(at) = joined.rfind(&head) else { return false };
    let i = starts.iter().rposition(|&s| s <= at).unwrap_or(0);
    let prompt = &joined[starts[i]..at];
    prompt.is_empty() || !lines[i + 1..].iter().any(|l| l.starts_with(prompt))
}
/// The last line the terminal shows, for the words of a failure.
fn last_line(screen: &str) -> String { screen.lines().map(str::trim).rfind(|l| !l.is_empty()).unwrap_or("").chars().take(200).collect() }

impl Herdr {
    /// `start` has herdr type `typed`, the command line of `kind`'s program, into `pane`. A shell not at its prompt yet
    /// is waited for (shell_ready.rs). Once the line is typed, it is never typed again: an error from herdr while the
    /// program comes up is waited out until herdr sees the agent (`SEEN_WITHIN_MS`). A pane where an agent ran before
    /// the start is herdr's own answer, at once: that agent is not this start's.
    pub fn start_typed_once(&self, pane: &str, kind: &str, typed: &str, mut start: impl FnMut() -> HRes<Value>) -> HRes<Value> {
        if matches!(self.agent_get(pane), Ok(Some(_))) { return start(); }
        let e = match self.prompt_loop(pane, Some(typed), start) { Ok(a) => return Ok(a), Err(e) => e };
        // herdr waited the start's own timeout already: what the program printed says why (api.rs `agent_start`).
        if e.code == "timeout" { return Err(e); }
        if let Ok(Some(a)) = self.agent_get(pane) { return Ok(a); } // no agent before the start: this one is its
        if !self.typed_pending(pane, typed) { return Err(e); } // nothing was typed, or the program quit: herdr's answer
        let began = crate::clock::now();
        while crate::clock::now() - began < SEEN_WITHIN_MS {
            crate::clock::pause(STEP_MS);
            if let Ok(Some(a)) = self.agent_get(pane) { return Ok(a); }
            if !self.typed_pending(pane, typed) { break; } // its shell's prompt is back: the program quit
        }
        let secs = (crate::clock::now() - began) / 1000;
        let screen = self.pane_read(pane, "recent", Some(40)).unwrap_or_default();
        Err(HerdrError { code: "not_seen".into(), message: format!("{kind}'s {TYPED} once, and not again, but herdr did not see {kind} come up within {secs} s. What herdr first said: {}. What its terminal shows last: {}", e.message.trim().trim_end_matches('.'), last_line(&screen)) })
    }
    /// Is `typed` the last line typed in `pane`, its program still there or coming up?
    pub(super) fn typed_pending(&self, pane: &str, typed: &str) -> bool { pending(&self.pane_read(pane, "recent", Some(40)).unwrap_or_default(), typed) }
}
