//! A task that waits for others to be done (`--after`, docs/after.md): what it waits for, checked when it is said
//! (each task exists, here or on a machine the board knows, and no task ends up waiting for itself), where each of those stands, and the
//! words a waiting task says. Done is the stage the board calls done, however it got there: merged, a research task's
//! report finished, or marked done. The pass that starts a task once its wait is over is after/pass.rs; what its agent
//! is told of the work before it is after/handed.rs.
pub mod change;
pub mod circle;
pub mod corrected;
pub mod far;
pub mod far_ask;
pub mod handed;
pub mod holds;
pub mod pass;

use crate::err::Res;
use crate::json::*;
use crate::remote::Machine;
use crate::store::keys::{repo_keys, say_id};
use crate::store::tasks::{find, get, Task};
use std::collections::HashMap;

/// What a delegation says about waiting: the tasks named with `--after` (None: what the task had; an empty list or
/// `none`: nothing), and `--now`: start it without waiting. `fresh` (`--fresh`): its agent in a new conversation.
#[derive(Default, Clone, Debug)]
pub struct Wait { pub after: Option<Vec<String>>, pub now: bool, pub fresh: bool }
/// The stage of a delegated task that waits for others. It holds no slot and nothing runs for it.
pub const STAGE: &str = "after";

/// Does it wait for others now? An archived task waits for nothing.
pub fn waiting(t: &Obj) -> bool { t.s("stage") == STAGE && !t.b("archivedAt") }

/// The tasks a text names: separated by commas or spaces. `none` (or nothing) names none.
pub fn refs_of(text: &str) -> Vec<String> {
    let v: Vec<String> = text.split(|c: char| c == ',' || c.is_whitespace()).filter(|s| !s.is_empty()).map(String::from).collect();
    if v.len() == 1 && v[0].eq_ignore_ascii_case("none") { vec![] } else { v }
}
/// What a task waits for, as kept on it: task ids.
pub fn after_of(t: &Obj) -> Vec<String> { strings(t.at("after")) }
/// A task as a person names it: `HSW-12` where its repo has a short key, else its id.
pub fn say(id: &str) -> String { if far::is_far(id) { far::say(id) } else { say_id(id, &repo_keys()) } }
/// Several tasks in one phrase: "a", "a and b", "a, b and c".
pub fn names(ids: &[String]) -> String {
    let n: Vec<String> = ids.iter().map(|i| say(i)).collect();
    match n.len() { 0 => String::new(), 1 => n[0].clone(), k => format!("{} and {}", n[..k - 1].join(", "), n[k - 1]) }
}
fn listed(ids: &[String]) -> String { ids.iter().map(|i| say(i)).collect::<Vec<_>>().join(", ") }
/// A waiting task's line: "queued after HSW-4, HSW-5", naming the tasks not done yet, and each machine of theirs that
/// does not answer: "queued after vm-yew:ela/3 · waiting for vm-yew: not reachable since 10:42". A task delegated
/// (tabbed) with `--after` is queued, as one that waits for a free slot is: it starts by itself once they are done.
pub fn waits_line(left: &[String]) -> String {
    if left.is_empty() { return crate::shown::queue::WAITING.into(); } // all done: the next pass queues it for a slot
    let line = format!("queued after {}", listed(left));
    match far::unreachable(left) { Some(w) => format!("{line} · {w}"), None => line }
}
/// A queued task's line on its row: another machine's row brings the one its own board says (`afterLine`, remote.rs),
/// as the tasks it names are that machine's to name (its keys, its machines).
pub fn row_line(r: &Obj) -> String { r.so("afterLine").map(String::from).unwrap_or_else(|| waits_line(&strings(r.at("afterLeft")))) }
/// A task a row waits for, named as the row's own board names it (`afterNames`, remote.rs), else as this one does.
fn say_on(r: &Obj, id: &str) -> String { r.at("afterNames").so(id).map(String::from).unwrap_or_else(|| say(id)) }
/// What another machine's board is sent of a task's wait, said here for it: its queued line and each task's name.
pub fn sent(t: &mut Obj) {
    if after_of(t).is_empty() { return; }
    let names: Obj = after_of(t).iter().map(|i| (i.clone(), json!(say(i)))).collect();
    if waiting(t) { t.put("afterLine", waits_line(&strings(t.at("afterLeft")))); }
    t.put("afterNames", names);
}
/// "once that is done", "once they are done": when a queued task starts by itself.
fn once(n: usize) -> &'static str { if n == 1 { "once that is done" } else { "once they are done" } }
/// What `list` says of a task in to do (nobody delegated it yet) that is to wait for others: "after HSW-4", naming the
/// ones not done yet (nothing once all are; nothing in any other stage, whose own words `list` says). It is only a
/// condition: such a task never starts by itself, and its row says nothing of it.
pub fn todo_line(t: &Obj) -> String {
    if t.s("stage") != "todo" || after_of(t).is_empty() { return String::new(); }
    let (left, _) = standing(t);
    if left.is_empty() { String::new() } else { format!("after {}", listed(&left)) }
}

/// Where a task that is waited for stands: done, not yet, never by itself (removed, archived: the reason, and the wait
/// is yours to decide), or held: it failed or was stopped, so the task waiting on it waits on whoever sets it going again
/// (the word: `failed`, `stopped: limit`). Held starts by itself once that task is done after all.
#[derive(Debug, PartialEq)]
pub enum Stand { Done, Open, Broken(String), Held(String) }
/// A queued task's line while a task it waits for is held: "waits on DEMO-16 (stopped: limit)".
pub fn held_line(id: &str, word: &str) -> String { format!("waits on {} ({word})", say(id)) }
pub fn stand_of(id: &str) -> Stand {
    if far::is_far(id) { return far::stand(id); }
    let Some(d) = get(id) else { return Stand::Broken(format!("{} was removed", say(id))) };
    if d.s("stage") == "done" { return Stand::Done; }
    if d.b("archivedAt") { return Stand::Broken(format!("{} was archived without being done", say(id))); }
    match d.s("stage") {
        "failed" if crate::limits::usage::of(&d).is_some() => Stand::Held("stopped: limit".into()),
        "failed" => Stand::Held("failed".into()),
        "nosummary" => Stand::Held("stopped without a summary".into()),
        "stopped" if d.b("limitStop") => Stand::Held("stopped at its limit".into()),
        "stopped" => Stand::Held("stopped".into()),
        "todo" if d.b("stoppedWaiting") => Stand::Held("stopped".into()), // stopped while it waited itself
        _ => Stand::Open,
    }
}
/// What a task still waits for, and the first reason it cannot go on by itself (a task removed or archived: yours to
/// decide). A task it waits for that is held is still waited for: `held` says the first.
pub fn standing(t: &Obj) -> (Vec<String>, Option<String>) { let (left, broken, _) = standing_held(t); (left, broken) }
pub fn standing_held(t: &Obj) -> (Vec<String>, Option<String>, Option<String>) {
    let (mut left, mut broken, mut held) = (vec![], None, None);
    for id in after_of(t) {
        match stand_of(&id) { Stand::Done => {}, Stand::Open => left.push(id), Stand::Broken(w) => { left.push(id); broken.get_or_insert(w); } Stand::Held(w) => { held.get_or_insert(held_line(&id, &w)); left.push(id); } }
    }
    (left, broken, held)
}

/// The tasks `refs` names, as ids, for task `me` to wait for (None: a task being added, which nothing waits for yet).
/// A task of another machine is named by its machine first (`vm-yew:ELA-3`) and asked for there. Refused, and nothing
/// changed, for a task or a machine that does not exist, a machine that does not answer, or a wait in a circle (or
/// one that cannot be followed to its end to know).
pub fn checked(me: Option<&str>, refs: &[String]) -> Res<Vec<String>> {
    let far_refs: Vec<(String, String, String)> = refs.iter().filter_map(|r| far::split(r).filter(|(p, _)| !circle::is_me(p)).map(|(p, rest)| (r.clone(), p, rest))).collect();
    let ms = if far_refs.is_empty() { vec![] } else { crate::remote::machines() };
    // Each machine asked once, about all of its tasks named.
    let mut answers: HashMap<String, Value> = HashMap::new();
    let mut by: Vec<(Machine, Vec<(String, String)>)> = vec![];
    for (r, p, rest) in &far_refs {
        // A name two machines share is refused: never the first machine of that name (remote/resolve.rs).
        let Some(m) = crate::remote::resolve::acted_on(p, &ms)? else { crate::fail!("{r}: {p} is not a machine the board knows (herdr machine list, or the board.machines setting): it cannot be waited for. Nothing was changed.") };
        match by.iter_mut().find(|(x, _)| x.label == m.label) { Some((_, v)) => v.push((r.clone(), rest.clone())), None => by.push((m, vec![(r.clone(), rest.clone())])) }
    }
    for (m, named) in &by {
        let locals: Vec<String> = named.iter().map(|(_, l)| l.clone()).collect();
        let got = far_ask::ask(m, &locals).map_err(|why| crate::err::Error::new(format!("{} did not answer ({why}), so {} cannot be checked: try again once it does. Nothing was changed.", m.label, named.iter().map(|(r, _)| r.as_str()).collect::<Vec<_>>().join(", "))))?;
        for ((r, l), a) in named.iter().zip(got) {
            if !a.b("found") { crate::fail!("No task {l} on {}: {r} cannot be waited for. Nothing was changed.", m.label); }
            answers.insert(r.clone(), json!({ "label": m.label, "a": a }));
        }
    }
    let mut out: Vec<String> = vec![];
    for r in refs {
        let id = if let Some(x) = answers.get(r) { far::id_of(x.s("label"), x.at("a").s("id")) } else {
            let local = far::split(r).filter(|(p, _)| circle::is_me(p)).map(|(_, rest)| rest).unwrap_or_else(|| r.clone());
            let d = find(&local).map_err(|e| crate::err::Error::new(format!("{}: it cannot be waited for. Nothing was changed.", e.msg)))?;
            if d.b("attemptOf") { d.t("attemptOf") } else { d.t("id") } // an attempt is its task's
        };
        if !out.contains(&id) { out.push(id); }
    }
    if let Some(me) = me {
        let mut g = circle::Graph::new(me, &out, ms);
        for x in answers.values() { g.take_in(x.s("label"), x.at("a")); }
        let found = g.circle(me).map_err(|why| crate::err::Error::new(format!("{} cannot wait for that: whether tasks would wait on each other cannot be checked, because {why}. Nothing was changed.", say(me))))?;
        if let Some(path) = found {
            let p: Vec<String> = path.iter().map(|i| g.say(i)).collect();
            crate::fail!("{} cannot wait for that: tasks would wait on each other ({}). Nothing was changed.", say(me), p.join(" → "));
        }
    }
    for (m, _) in &by { far_ask::note_answers(&m.label, &answers.values().filter(|x| x.s("label") == m.label).map(|x| x.at("a").clone()).collect::<Vec<_>>()); }
    Ok(out)
}

/// What a delegated task that waits says it does: "is queued after a and starts by itself once that is done", or why
/// it waits for you, or that its herdr session does not run. None for a task that goes on to a slot, or does not wait.
pub fn waiting_words(t: &Obj) -> Option<String> {
    let lost = if t.b("host") { t.so("noSession").map(String::from) } else { crate::flow::lost_session::why(t) };
    if let (Some(w), "queued") = (&lost, t.s("stage")) { return Some(format!("waits: {w}")); }
    if !waiting(t) { return None; }
    let left = strings(t.at("afterLeft"));
    if left.is_empty() { return Some(over_words(lost)); }
    Some(match (t.so("afterBlocked"), t.so("afterHeld")) { (Some(w), _) => format!("waits for you: {w}"), (None, Some(h)) => format!("{h} and starts by itself once that is done"), _ => format!("is {} and starts by itself {}{}", waits_line(&left), once(left.len()), lost.map(|w| format!(" ({w})")).unwrap_or_default()) })
}
/// A wait that is over, before the pass that queues the task: its session does not run (`lost`), or a slot is next.
fn over_words(lost: Option<String>) -> String { match lost { Some(w) => format!("waits: {w}"), None => format!("is {}", crate::shown::queue::WAITING) } }
/// The task panel's line about waiting, from the task alone: its label ("Starts after", "Waited for", "To wait for" on
/// one not delegated yet) and each task with whether it is done.
pub fn panel_line(r: &Obj) -> Option<(&'static str, String)> {
    let all = after_of(r);
    let left = strings(r.at("afterLeft"));
    let each = || all.iter().map(|i| if left.contains(i) || !r.has("afterLeft") { say_on(r, i) } else { format!("{} (done)", say_on(r, i)) }).collect::<Vec<_>>().join(", ");
    if waiting(r) { return Some(("Starts after", each())); }
    let done = r.arr("afterDone");
    if !done.is_empty() { return Some(("Waited for", done.iter().map(|d| format!("{} ({})", say_on(r, d.s("id")), if d.b("done") { "done" } else { "not done" })).collect::<Vec<_>>().join(", "))); }
    (!all.is_empty()).then(|| ("To wait for", each()))
}
/// Said to a delegation of a task that already waits: it starts by itself, or early when asked.
pub fn still_waits(t: &Task) -> String {
    let id = t.t("id");
    let (left, broken, held) = standing_held(t);
    let lost = crate::flow::lost_session::why(t);
    let now = match (broken, held) { (Some(w), _) => format!("{} waits for you: {w}.", say(&id)), (None, Some(h)) => format!("{} {h}: it starts by itself once that is done.", say(&id)), _ if left.is_empty() => format!("{} {}.", say(&id), over_words(lost)), _ => format!("{} is still {}{}: it starts by itself {}.", say(&id), waits_line(&left), lost.map(|w| format!(" · {w}")).unwrap_or_default(), once(left.len())) };
    format!("{now} To start it now anyway: herdr-projects delegate {id} --now. To stop it waiting: herdr-projects after {id} --clear")
}
/// What a task's wait comes to as its delegation is recorded (actions/start.rs), with `t` already queued: it waits
/// (stage "after", its line), or it goes on to a slot with what it waited for handed over.
pub fn on_delegate(t: &mut Task, now: bool) {
    for k in ["afterLeft", "afterBlocked", "afterHeld", "afterDone", "afterEarly", "stoppedWaiting"] { t.del(k); }
    if after_of(t).is_empty() { t.del("after"); return; }
    let (left, broken, held) = standing_held(t);
    if now || left.is_empty() { handed::hand_over(t, now && !left.is_empty()); return; }
    t.put("stage", STAGE);
    note_wait(t, left, broken, held);
}
/// Where its wait stands, written on a waiting task: what is left, why it cannot go on by itself, and its line. A task it
/// waits for was removed or archived (`broken`): yours to decide. One that failed or was stopped (`held`): it waits on
/// that task, apart from "needs you", and goes on once that one is done.
fn note_wait(t: &mut Obj, left: Vec<String>, broken: Option<String>, held: Option<String>) {
    let held = held.filter(|_| broken.is_none());
    t.put("msg", broken.clone().or(held.clone()).unwrap_or_else(|| waits_line(&left)));
    t.put("afterLeft", left);
    t.put("afterBlocked", broken.map(Value::from).unwrap_or(Value::Null));
    t.put("afterHeld", held.map(Value::from).unwrap_or(Value::Null));
}
/// The same worked out for whoever shows the task, never saved: no pass keeps an archived or stopped one up to date
/// (none may start by itself), and what it was to wait for may be done since.
pub fn stands_now(t: &mut Obj) {
    if after_of(t).is_empty() || t.s("stage") == "done" || !t.arr("afterDone").is_empty() { return; }
    let (left, broken, held) = standing_held(t);
    if waiting(t) { note_wait(t, left, broken, held); return; }
    t.put("afterLeft", left);
    for k in ["afterBlocked", "afterHeld"] { t.put(k, Value::Null); }
    if t.s("stage") == STAGE { t.put("msg", ""); }
}
