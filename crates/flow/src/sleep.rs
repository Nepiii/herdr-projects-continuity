//! Sleeping agents: the agent of a task that waits (for you, for someone else, for your yes) and has been at rest for
//! `agents.sleepAfter` is closed to free its memory, when nothing else runs in its space; its worktree, branch and
//! conversation stay (sleep/pass.rs). Whatever talks to it opens it again first, in the same conversation
//! (sleep/wake.rs). docs/sleep.md.
pub mod pass;
pub mod wake;

/// Since when a task's agent sleeps (0: it does not).
pub fn since(t: &crate::json::Obj) -> i64 { use crate::json::*; t.at("asleep").i("at") }
