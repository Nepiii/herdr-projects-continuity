//! A coordinator whose program ended before it read what was sent (`claude --resume` ending at once, after a change of
//! account): started again, and once two resumes in a row of one conversation ended so, in a new conversation, with the
//! same role and settings. A line of the board's says so in the chat, then what was never read goes in. One that ends in
//! a new conversation too is not tried again by itself: its error says why, and its old conversation is kept for the
//! next try, since it was not what stopped it.
use super::co::Co;
use super::state::{change, dir_of, get};
use super::task_news::WORDS;
use crate::agents::start_failed;
use crate::clock::now;
use crate::delegate::fresh::ENDED_MAX;
use crate::err::Res;
use crate::herdr::Herdr;
use crate::json::*;
use crate::store::tasks::one_line;
use crate::submit::give_up;

/// The start's answer for a program that never came up, or ended while it did.
const AT_START: &str = "ended as it started";
/// An error as its state keeps it.
pub fn kept(msg: &str) -> String { let m = one_line(msg, 400); if m.is_empty() { "it could not be started".into() } else { m } }

/// Its program ended and what it never read waits again. Ok: start it again (in a new conversation when it is time).
pub fn after(co: &Co, api: &Herdr) -> Res<()> {
    let c = get(co).unwrap_or_default();
    // It read something in this run, or an older version started it: nothing is known against its conversation.
    if !c.b("startedAs") || (c.b("arrived") && c.at("arrived") == c.at("startedAt")) { return Ok(()); }
    let screen = if c.b("pane") { give_up::screen(api, c.s("pane"), None) } else { String::new() };
    count(co, c.s("startedAs") == "resume", "ended before it read what was sent", &screen)
}
/// The same for one that ended while it was being started, on its conversation (`resume`).
pub fn at_start(co: &Co, screen: &str) -> Res<()> { count(co, true, AT_START, screen) }

fn count(co: &Co, resume: bool, how: &str, screen: &str) -> Res<()> {
    let lines: Vec<&str> = screen.lines().map(str::trim).filter(|l| !l.is_empty()).collect();
    let c = get(co).unwrap_or_default();
    start_failed::log(&dir_of(co).join("start.log"), c.at("run").s("kind"), &format!("Its program {how} ({}).\n\nThe last lines of its terminal:\n{}", if resume { format!("conversation {}, reopened", c.s("session")) } else { "a new conversation".into() }, lines[lines.len().saturating_sub(15)..].join("\n")));
    if resume {
        change(co, |c| {
            let session = c.t("session");
            let n = 1 + if c.at("resumeEnded").s("session") == session { c.at("resumeEnded").i("n") } else { 0 };
            c.put("resumeEnded", json!({ "session": session, "n": n }));
            if n >= ENDED_MAX { anew(c, &session); }
            true
        })?;
        return Ok(());
    }
    let also = if get(co).is_some_and(|c| c.at("freshStart").b("open")) { ", also in a new conversation" } else { "" };
    restore(co);
    let last = lines[lines.len().saturating_sub(3)..].join(" / ");
    crate::fail!("its program {how}{also}.{} More in {}.", if last.is_empty() { String::new() } else { format!(" Its terminal ends with: {}", one_line(&last, 200)) }, dir_of(co).join("start.log").display())
}
/// The next start makes a new conversation; the board's line goes in first, before what was never read.
fn anew(c: &mut Obj, session: &str) {
    let why = format!("its conversation {session} ended {ENDED_MAX} times in a row before it read what was sent");
    c.put("freshStart", json!({ "at": now(), "why": why, "auto": true, "open": true, "session": session, "transcript": c.at("transcript"), "since": c.at("since") }));
    c.put("freshPending", true);
    for k in ["session", "transcript", "seen", "mark"] { c.put(k, Value::Null); }
    let t = format!("{WORDS} your earlier conversation would not start again (its program ended {ENDED_MAX} times in a row before it read what was sent), so this is a new one: same role, same settings, nothing of the old one in it. What was sent and never read follows, in order.");
    let mut q = vec![json!({ "id": crate::util::uuid(), "text": t, "said": t, "fresh": true, "at": now() })];
    q.extend(c.arr("queue").iter().filter(|m| !m.b("fresh")).cloned());
    c.put("queue", q);
}
/// The new conversation did not start either: the old one was not why. It is the one the next try reopens.
pub fn restore(co: &Co) {
    let _ = change(co, |c| {
        if !c.at("freshStart").b("open") { return false; }
        let f = c.at("freshStart").clone();
        for k in ["session", "transcript", "since"] { c.put(k, f.at(k).clone()); }
        c.del("freshPending"); c.del("freshStart");
        let q: Vec<Value> = c.arr("queue").iter().filter(|m| !m.b("fresh")).cloned().collect();
        c.put("queue", q);
        true
    });
}
