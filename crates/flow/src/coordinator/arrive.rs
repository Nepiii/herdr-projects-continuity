//! Has what the board typed into a coordinator arrived? A message typed in is kept (`given` in its state) until its
//! words stand in the coordinator's saved conversation, or herdr saw it take them where no conversation can be read. Till
//! then it still waits: the board and `coordinator` count it, and `coordinator tell` does not say `sent`. Its program
//! ended before that: back at the front of the queue, in order, once each, and it is started again (ended.rs).
use super::co::Co;
use super::state::{change, get};
use super::{ended, pump::pumped_by_other, which};
use crate::agents::kinds::kind;
use crate::clock::now;
use crate::herdr::Herdr;
use crate::json::*;
use crate::status_words::COORDINATOR_UNSENT;

/// How long a program that runs on, with no sign that it has the words, is waited for before the board says so.
const BOUND_MS: i64 = 180_000;
/// How long `coordinator tell` waits to hear whether its message arrived.
pub const TELL_MS: i64 = 10_000;

/// Where what was typed in stands: nothing left to know, some not known to have arrived, or its program ended first.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Stand { Clear, Waits, Ended }

/// The pump typed `m` in (`c` its state, in that write). `words`: as typed, with the board's line; `mark`: what herdr
/// said of it just before (submit.rs `mark_of`); `since`: the moment before it was typed.
pub fn typed(c: &mut Obj, m: &Value, words: &str, mark: Option<&Value>, since: i64) {
    let mut m = m.clone();
    if let Some(o) = m.as_object_mut() { o.del("handing"); }
    let mut l = c.arr("given").to_vec();
    l.push(json!({ "msg": m, "words": words, "at": now(), "since": since, "busy": mark.is_some_and(|m| m.b("busy")), "comp": mark.map(|m| m.at("comp").clone()) }));
    c.put("given", l);
}
/// What still waits: typed in and not known to have arrived, then the queue.
pub fn waiting(c: &Obj) -> Vec<Value> { c.arr("given").iter().map(|g| g.at("msg").clone()).chain(c.arr("queue").iter().cloned()).collect() }
/// The same, without what waits for a turn that is going on to end: that is on its way.
pub fn undelivered(c: &Obj) -> Vec<Value> { c.arr("given").iter().filter(|g| !g.b("busy") || g.b("lost")).map(|g| g.at("msg").clone()).chain(c.arr("queue").iter().cloned()).collect() }
/// A command of the program's own (`/compact`): its conversation does not hold it as it was typed, or is a new one after it.
fn command(words: &str) -> bool {
    words.trim().strip_prefix('/').and_then(|w| w.split_whitespace().next()).is_some_and(|w| w.chars().all(|c| c.is_ascii_alphanumeric() || "-_:".contains(c)))
}
fn same(a: &Value, b: &Value) -> bool { a.at("at") == b.at("at") && a.at("msg").at("id") == b.at("msg").at("id") }

fn at_work(a: &Value) -> bool { ["working", "blocked"].contains(&a.s("agent_status")) }
/// Is it in a turn, or did it finish one, since `g` went in?
fn turned(a: Option<&Value>, g: &Value) -> bool { a.is_some_and(|a| at_work(a) || (!a.at("completion_seq").is_null() && a.at("completion_seq") != g.at("comp"))) }
/// Has everything typed in arrived, for who would press enter again (submit.rs)? None: nothing tells.
pub fn all_in(co: &Co, api: &Herdr) -> Option<bool> {
    let c = get(co)?;
    let agent = api.agent_get(c.s("pane")).ok().flatten();
    let read = which::read(co, &c, &|g| g.b("turned") || turned(agent.as_ref(), g));
    if read.held.iter().any(|h| *h == Some(false)) { Some(false) } else { read.held.iter().copied().collect::<Option<Vec<_>>>().filter(|l| !l.is_empty()).map(|_| true) }
}
/// One look at everything typed in. A program that ended first: what it never took is back in the queue (`Ended`).
pub fn look(co: &Co, api: &Herdr) -> Stand {
    let Some(c) = get(co) else { return Stand::Clear };
    if c.arr("given").is_empty() { return Stand::Clear; }
    let agent = if c.b("pane") { match api.agent_get(c.s("pane")) { Ok(a) => a, Err(_) => return Stand::Waits } } else { None };
    let working = agent.as_ref().is_some_and(at_work);
    let run = c.at("run").s("kind");
    // One the board knows the conversation of, though its file may not be there yet: nothing was read before it is.
    let known = kind(run).is_some_and(|k| k.reads_turn) && c.b("session");
    let (mut arrived, mut lost, mut left) = (vec![], false, vec![]);
    let read = which::read(co, &c, &|g| g.b("turned") || turned(agent.as_ref(), g));
    for (g, said) in c.arr("given").iter().zip(read.held.iter().copied()) {
        let said = if command(g.s("words")) && said == Some(false) { None } else { said };
        // With no conversation to read, herdr's word stands (submit.rs `confirm`): of a known one, that it is in a turn or
        // finished one since.
        let turn = turned(agent.as_ref(), g);
        if said == Some(true) || (said.is_none() && (g.b("busy") || turn || (agent.is_some() && !known))) { arrived.push(g.clone()); continue; }
        let mut g = g.clone();
        if turn { g["turned"] = json!(true); }
        // At rest for minutes with no word of it. A command that enter was seen to take leaves no other trace.
        if working || agent.is_none() { g["rest"] = Value::Null; } else if !g.b("rest") { g["rest"] = json!(now()); }
        else if !g.b("lost") && now() - g.i("rest") >= BOUND_MS {
            if command(g.s("words")) && c.s("error") != COORDINATOR_UNSENT { arrived.push(g); continue; }
            g["lost"] = json!(true); lost = true;
        }
        left.push(g);
    }
    let now_left = change(co, |c| {
        read.keep(c);
        if !arrived.is_empty() {
            let run = c.at("startedAt").clone();
            c.put("arrived", run); c.del("resumeEnded");
            if c.at("freshStart").b("open") { c.obj_mut("freshStart").put("open", false); } // the new conversation it is
        }
        // Another look may have been here meanwhile: only what is still there is kept.
        let l: Vec<Value> = c.arr("given").iter().filter(|g| !arrived.iter().any(|a| same(a, g))).map(|g| left.iter().find(|x| same(x, g)).unwrap_or(g).clone()).collect();
        if lost { c.put("error", COORDINATOR_UNSENT); } else if l.is_empty() && !arrived.is_empty() && c.s("error") == COORDINATOR_UNSENT { c.put("error", ""); }
        c.put("given", l);
        true
    }).unwrap_or(c);
    if now_left.arr("given").is_empty() { return Stand::Clear; }
    if agent.is_some() { return Stand::Waits; }
    back(co);
    Stand::Ended
}
/// The same, given a few seconds: a program writes a text down just after it took it, and one that ends does so soon.
/// `busy`: typed into a turn, which is no moment's wait (the tick looks). No waiting in a test, whose program answers at once.
pub fn settled(co: &Co, api: &Herdr, busy: bool) -> Stand {
    for _ in 0..10 {
        match look(co, api) { Stand::Waits if !busy && !crate::runner::inline() => crate::clock::sleep_ms(500), s => return s }
    }
    Stand::Waits
}
/// Its program is gone: what it never took waits at the front of the queue again, in the order it was sent.
pub fn back(co: &Co) {
    let _ = change(co, |c| {
        let mut front: Vec<Value> = vec![];
        for g in c.arr("given").to_vec() {
            let m = g.at("msg").clone();
            let id = m.t("id");
            if m.b("autopilot") && !crate::autopilot::wake::untyped(c, &id) { continue; } // autopilot let go of it meanwhile
            if front.iter().chain(c.arr("queue")).any(|x| x.b("id") && x.s("id") == id) { continue; }
            let l: Vec<Value> = c.arr("where").iter().filter(|x| id.is_empty() || x.s("id") != id).cloned().collect();
            c.put("where", l);
            crate::silent::coordinator::back(c, &m);
            front.push(m);
        }
        front.extend(c.arr("queue").iter().cloned());
        c.put("queue", front); c.put("given", Vec::<Value>::new()); c.put("typed", Value::Null);
        if c.s("error") == COORDINATOR_UNSENT { c.put("error", ""); } // its box is gone with it
        true
    });
}
/// Words typed into a turn the Coordinator was in the middle of: one look per tick, at most one enter.
pub fn look_typed(co: &Co, c: &Obj) {
    let mut mark = c.at("typed").clone();
    let was = mark.clone();
    let api = Herdr::new(Some(co.socket.clone()));
    let r = crate::submit::look(&api, c.s("pane"), &mut mark, Some(&|| all_in(co, &api)));
    let done = matches!(r, "took" | "unknown" | "lost");
    if done || mark != was {
        let (at, typed_at) = (c.at("typed").at("at").clone(), c.at("typed").at("typedAt").clone());
        let _ = change(co, |x| { if *x.at("typed").at("typedAt") != typed_at || *x.at("typed").at("at") != at { return false; } x.put("typed", if done { Value::Null } else { mark.clone() }); if r == "lost" { x.put("error", COORDINATOR_UNSENT); } true });
    }
}
/// The tick's look, for what a pump left open: words typed into a turn, a program that ended later.
pub fn tick(co: &Co, c: &Obj) {
    if c.arr("given").is_empty() || pumped_by_other(c) || !crate::store::marks::due(&co.mark("coordinator-arrive"), 2000) { return; }
    let api = Herdr::new(Some(co.socket.clone()));
    if look(co, &api) != Stand::Ended || c.b("stopped") || c.b("want") { return; }
    if let Err(e) = ended::after(co, &api) { let _ = change(co, |c| { c.put("error", ended::kept(&e.msg)); true }); }
}

/// What a sender is told of its message.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Arrival { Arrived, Waits(String), Failed(String) }
pub fn arrival(co: &Co, id: &str) -> Arrival {
    let c = get(co).unwrap_or_default();
    let given = c.arr("given").iter().find(|g| g.at("msg").s("id") == id);
    if given.is_none() && !c.arr("queue").iter().any(|m| m.s("id") == id) { return Arrival::Arrived; }
    if c.b("error") && !super::state::pumping(&c) { return Arrival::Failed(c.t("error")); }
    Arrival::Waits(if given.is_some_and(|g| g.b("busy")) { "it is in a turn, and reads the message in or after it" } else if given.is_some() { "it was typed in, and nothing shows yet that it was read" } else { "it is being started, or a dialog is open on its screen" }.into())
}
/// The same, once it is known or `ms` have passed. One typed into a turn is not waited for: that can take an hour.
pub fn wait(co: &Co, id: &str, ms: i64) -> Arrival {
    let until = now() + ms;
    loop {
        let a = arrival(co, id);
        let busy = get(co).is_some_and(|c| c.arr("given").iter().any(|g| g.at("msg").s("id") == id && g.b("busy")));
        // In a test the pump runs in this very process, after this.
        if !matches!(a, Arrival::Waits(_)) || busy || crate::runner::inline() || now() >= until { return a; }
        crate::clock::sleep_ms(300);
    }
}
/// Words for the sender of the last message in `c` (as `send` gave it back): `sent` only when it arrived. One that needs
/// someone to act (it does not start) is an error, its message kept.
pub fn told(co: &Co, c: &Obj, ms: i64) -> crate::err::Res<String> {
    let name = co.name();
    match wait(co, c.arr("queue").last().map(|m| m.s("id")).unwrap_or(""), ms) {
        Arrival::Arrived => Ok(format!("sent to the {name}")),
        Arrival::Waits(why) => Ok(format!("queued for the {name}, not arrived yet: {why}. It is delivered by itself; until then \"herdr-projects coordinator{}\" lists it as waiting", match co.repo() { Some(r) => format!(" --project {r}"), None if co.is_top() => String::new(), None => " --machine".into() })),
        Arrival::Failed(e) => crate::fail!("Queued for the {name}, but not delivered: {e}\nThe message is kept, and goes in when it starts."),
    }
}
/// The same for a sender on another machine: words in every case, since the message is kept here and not to be sent again.
pub fn told_far(co: &Co, c: &Obj, to: &str) -> String {
    match told(co, c, 3000) { Ok(s) if s.starts_with("sent to ") => format!("sent to {to}"), Ok(s) => s, Err(e) => e.msg }
}
