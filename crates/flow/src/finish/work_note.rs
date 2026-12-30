//! Which closing note describes the work a pull request is opened for. An agent writes its note, then often takes more
//! turns before it reports its work finished (a command of its own that ends, a wake it asked for, a message): the note's
//! age says nothing. What does is what its agent said with it: a note is of this work unless it was spent. It is spent
//! where that is known, once: a turn that ended waiting (`report --state blocked`, `dropped`) or on a question in words
//! with no report (as the board shows it, state.rs), a plan or a chat, another conversation of an agent, a merge. The task keeps the last one spent in `noteSpent` (`{at, why}`, the file's own
//! time: written again, it is another note), and why the one there was not used in `noteNotUsed` (`details` has it).
use crate::chat_rest::asks_in_words;
use crate::flow::{ready, task::note_stat};
use crate::json::*;
use crate::store::tasks::Task;

pub const ASKED: &str = "it was written for a question or a wait that is over: its agent did not write it again since";
pub const PLAN: &str = "it was written for the plan, not for the work";
pub const CHAT: &str = "it was written in a chat, not for work to land";
const TURNED: &str = "it was written before the task became work of another kind";
pub const RUN: &str = "it was written in an earlier conversation on this task, not by the agent that finished the work";
pub const MERGED: &str = "it is of work that was merged already";
const EMPTY: &str = "it is empty";

/// The note there is now is not of the work that comes next.
pub fn spend(t: &mut Task, why: &str) {
    if let Some(n) = note_stat(t) { t.put("noteSpent", json!({ "at": n.0, "why": why })); }
}
/// The turn that ends here left the task waiting: the note written in it is the question, and so is one from before it
/// that holds the question reported, or that only asks (`only_asks`). Another one from before it stays the work's. Called
/// before a new turn is armed; its stop may not have been seen: then a note of this turn that ends on a question is one.
pub fn asked(t: &mut Task) {
    let Some(n) = note_stat(t) else { return };
    if !super::waiting::waits(t) {
        if t.s("stage") == "working" && !ready::pending(t) && asks_in_words(&n.1) && (n.0 > t.f("armedAt") || only_asks(&n.1)) { in_words(t); }
        return;
    }
    let question = t.at("question").s("text").trim();
    if n.0 > t.f("armedAt") || only_asks(&n.1) || (!question.is_empty() && n.1.contains(question)) { spend(t, ASKED); }
}
/// A turn ended with no report, and `said` last: on a question, the note written in it is that question, or one from
/// before it that only asks.
pub fn rested(t: &mut Task, said: &str) {
    if !asks_in_words(said) { return; }
    if note_stat(t).is_some_and(|n| n.0 > t.f("armedAt") || only_asks(&n.1)) { in_words(t); }
}
/// A note with nothing but a question: it ends on one, or is a single paragraph with one in it. A question mark in a
/// note of work says nothing: one with a line a CI looks for (`Demande :`, `Corrige :`) or a title is the work's.
fn only_asks(note: &str) -> bool {
    if note.lines().any(|l| super::pr_body::looked_for(l) || l.starts_with('#')) { return false; }
    asks_in_words(note) || (!note.lines().any(|l| l.trim().is_empty()) && crate::re!(r"\?[*_)»]*(\s|$)").is_match(note))
}
/// Spent once another turn begins: finished by hand as it stands (actions/finish_stuck.rs), the note is still that turn's.
/// One spent before stays as it was: its turn is over already.
fn in_words(t: &mut Task) {
    if t.at("noteSpent").is_object() && note_stat(t).is_some_and(|n| n.0 <= t.at("noteSpent").f("at")) { return; }
    spend(t, ASKED);
    let armed = t.at("armedAt").clone();
    t.obj_mut("noteSpent").put("armed", armed);
}
/// The task's kind changed (chat only or research only, or no longer): what it said as the other kind is not this work's.
pub fn turned(t: &mut Task) {
    if t.b("researchTurned") || t.b("chatTurned") { spend(t, TURNED); }
    t.del("researchTurned"); t.del("chatTurned");
}
/// The work landed: neither its note nor the words kept from it describe what comes after.
pub fn merged(t: &mut Task) { spend(t, MERGED); t.del("prText"); }
/// The note of this work, if there is one. One that is there and is not used leaves its reason on the task.
pub fn of_work(t: &mut Task) -> Option<String> {
    t.del("noteNotUsed");
    let (at, words) = note_stat(t)?;
    let spent = t.at("noteSpent");
    let over = !spent.has("armed") || spent.at("armed") != t.at("armedAt");
    let why = if spent.is_object() && at <= spent.f("at") && over { spent.t("why") } else if words.chars().all(|c| c.is_control() || c.is_whitespace()) { EMPTY.into() } else { return Some(words) };
    t.put("noteNotUsed", why);
    None
}
