//! A coordinator that is silent: what the board typed into it (news, an event an autopilot wake says, your words, an
//! agent's) that it took no turn on, or that could not go in at all, for `board.silentAfter`. It is sent again by the way
//! of the news, which starts its program; after two, the task it is about (the one the news named, whose agent sent it, or
//! that you had open) needs you, its stage untouched (`silentCo` on it), until the coordinator takes a turn. One you
//! stopped stays stopped, but for what it never took. Kept in its state (`silent`): one entry per thing that waits, each with a time of its own.
//! With its autopilot off, what is about an event is let go: the board tells it none (coordinator/task_news.rs).
use crate::coordinator::co::Co;
use crate::coordinator::look::look as look_of;
use crate::coordinator::requests::kick;
use crate::coordinator::state::{change, get, pumping};
use crate::coordinator::announce::{as_item, say as said};
use crate::coordinator::task_news::news_of;
use crate::herdr::Herdr;
use crate::json::*;
use crate::store::tasks::{find, one_line, update, Change};

/// With reminders off, when what was not taken goes in again.
const LOST_MS: i64 = 15 * 60000;
/// How often the time of the last look is kept.
const LOOKED_MS: i64 = 5000;
/// What waits in one message, one entry each: news per event (by its number), the rest as a whole. `reasons`: a wake's.
fn entries(m: &Value, reasons: &[Value]) -> Vec<Obj> {
    let one = |key: String, about: Value, item: Value| obj(json!({ "key": key, "about": about, "item": item, "news": m.b("news"), "n": 0, "at": m.at("at") }));
    let event = |i: &Value| one(i.t("id"), if i.b("task") { json!([{ "task": i.at("task"), "event": i.at("event") }]) } else { json!([]) }, i.clone());
    if m.b("autopilot") {
        // Only its events: turning on and the timer ask for nothing that waits.
        return reasons.iter().filter(|r| r.b("task")).map(|r| if r.b("item") { event(r.at("item")) } else { one(r.t("words"), json!([{ "task": r.at("task"), "event": r.at("event") }]), json!({ "said": r.at("words") })) }).collect();
    }
    if m.b("news") { return m.arr("items").iter().map(|i| event(&as_item(i))).collect(); }
    let about: Vec<Value> = [m.at("sender").s("task"), m.at("where").s("task")].into_iter().filter(|t| !t.is_empty()).map(|t| json!({ "task": t })).collect();
    vec![one(m.t("id"), json!(about), json!({ "said": one_line(m.s("said"), 200) }))]
}
pub fn list_of(c: &Obj) -> Vec<Obj> { c.arr("silent").iter().filter_map(|x| x.as_object().cloned()).collect() }
/// What an entry says (an earlier version kept its words only).
pub fn item_of(x: &Obj) -> Value { if x.at("item").is_object() { x.at("item").clone() } else { as_item(x.at("said")) } }
/// These were typed in and not taken (coordinator/announce.rs): they wait to go in again.
pub fn not_in(c: &mut Obj, items: &[Value]) {
    let mut list = list_of(c);
    for mut e in entries(&json!({ "news": true, "items": items, "at": crate::clock::now() }), &[]) {
        match list.iter_mut().find(|x| x.s("key") == e.s("key")) { Some(x) => { x.put("held", true); x.put("lost", true); x.put("at", crate::clock::now()); } None => { e.put("held", true); e.put("lost", true); list.push(e); } }
    }
    c.put("silent", list);
}
/// The board's own reminder: which entries it says again.
fn again(m: &Value) -> bool { m.at("again").is_array() }
/// The pump typed this message in (`c`, in that write).
pub fn typed(c: &mut Obj, m: &Value, run: i64, seq: &Value, rest: bool) {
    let mut list = list_of(c);
    let at = crate::clock::now();
    let keys: Vec<String> = if again(m) { strings(m.at("again")) } else {
        let reasons = if c.at("autopilot").at("wake").s("id") == m.s("id") { c.at("autopilot").at("wake").arr("reasons").to_vec() } else { vec![] };
        let new = entries(m, &reasons);
        for mut e in new.clone() {
            e.put("at", at);
            match list.iter_mut().find(|x| x.s("key") == e.s("key")) {
                Some(x) if x.b("held") => { x.put("at", at); x.del("looked"); }
                Some(_) => {}
                None => list.push(e),
            }
        }
        new.iter().map(|e| e.t("key")).collect()
    };
    for x in list.iter_mut().filter(|x| keys.iter().any(|k| k == x.s("key")) || (x.b("gaveUp") && !x.b("held"))) { x.put("held", false); x.del("lost"); x.del("looked"); x.put("run", run); x.put("seq", seq.clone()); x.put("rest", rest); }
    c.put("silent", list);
}
/// Typed in, and its program ended before it took it: it waits to go in again (coordinator/arrive.rs).
pub fn back(c: &mut Obj, m: &Value) {
    let keys: Vec<String> = if again(m) { strings(m.at("again")) } else { entries(m, &[]).iter().map(|e| e.t("key")).collect() };
    let mut list = list_of(c);
    for x in list.iter_mut().filter(|x| !x.b("gaveUp") && keys.iter().any(|k| k == x.s("key"))) { x.put("held", !again(m)); }
    c.put("silent", list);
}
/// What could not go in (its program would not start, a dialog).
fn held(c: &Obj) -> Vec<Obj> {
    let mut out: Vec<Obj> = c.arr("queue").iter().filter(|m| !m.b("autopilot") && !again(m)).flat_map(|m| entries(m, &[])).collect();
    let pending: Vec<Value> = c.at("news").arr("pending").iter().filter(|i| c.at("news").b("failed") || i.b("lost")).cloned().collect();
    out.extend(entries(&json!({ "news": true, "items": pending, "at": crate::clock::now() }), &[]));
    out
}
fn unflag(e: &Obj) { for id in e.arr("flagged") { let _ = update(text(id).as_str(), |t| { t.del("silentCo"); Ok(Change::Write) }); } }
/// `after` 0: no reminders (`board.silentAfter none`); what was typed in and not taken goes in again all the same.
pub fn look(co: &Co, rows: &[Obj], now: i64, after: i64) {
    let (none, after) = (after <= 0, if after <= 0 { LOST_MS } else { after });
    let Some(c) = get(co) else { return };
    let waits = held(&c);
    if waits.is_empty() && c.arr("silent").is_empty() {
        if c.b("silentAt") { let _ = change(co, |c| { c.del("silentAt"); true }); }
        return;
    }
    // What waits to go in is noted even while a pump is at work on it; what is in no queue any more waits no longer.
    let working = pumping(&c) || c.b("want");
    let Ok(c) = change(co, |c| {
        let waits = held(c);
        let was = list_of(c);
        let mut list = was.clone();
        if !working { list.retain(|x| !x.b("held") || x.b("gaveUp") || waits.iter().any(|w| w.s("key") == x.s("key"))); }
        // Autopilot off, the board tells it no event (coordinator/task_news.rs): nor again.
        if !c.at("autopilot").b("on") { list.retain(|x| x.b("gaveUp") || !of_event(x)); }
        // The machine's clock was set back since the last look: what had waited by then still has.
        let back = c.i("silentAt") - now;
        if back > 0 { for x in list.iter_mut().filter(|x| x.b("looked")) { x.put("at", x.i("at") - back); } }
        for x in list.iter_mut() { if x.i("at") > now { x.put("at", now); } }
        for mut w in waits { if !list.iter().any(|x| x.s("key") == w.s("key")) { w.put("held", true); list.push(w); } }
        for x in list.iter_mut().filter(|x| !x.b("looked")) { x.put("looked", true); }
        if list == was && (0..LOOKED_MS).contains(&(now - c.i("silentAt"))) { return false; }
        c.put("silentAt", now);
        c.put("silent", list);
        true
    }) else { return };
    if working { return; }
    let agent = if c.b("pane") { match Herdr::new(Some(co.socket.clone())).agent_get(c.s("pane")) { Ok(a) => a, Err(_) => return } } else { None };
    let status = agent.as_ref().map(|a| a.t("agent_status"));
    let busy = status.as_deref() == Some("working");
    // It took a turn on what went in: it works, or herdr counted one finished since.
    let took = |x: &Obj| !x.b("held") && ((busy && x.b("rest")) || agent.as_ref().is_some_and(|a| x.i("run") == c.i("startedAt") && !a.at("completion_seq").is_null() && a.at("completion_seq") != x.at("seq")));
    let list = list_of(&c);
    if list.iter().any(took) {
        let _ = change(co, |c| { let l: Vec<Obj> = list_of(c).into_iter().filter(|x| !list.iter().any(|y| took(y) && y == x)).collect(); c.put("silent", l); true });
        for x in list.iter().filter(|x| took(x)) { unflag(x); }
    }
    let list: Vec<Obj> = list.into_iter().filter(|x| !took(x)).collect();
    let stopped = c.b("stopped"); // you stopped it: only what it never took goes in, as news starts it
    if busy || status.as_deref() == Some("blocked") { // in a turn, or a dialog that is yours: the silence starts after it
        let _ = change(co, |c| { let mut l = list_of(c); for x in l.iter_mut().filter(|x| !x.b("gaveUp")) { x.put("at", now); } c.put("silent", l); true });
        return;
    }
    if status.as_deref() == Some("unknown") { return; } // herdr cannot tell
    // A task that waits for you, in the queue or at its provider's limit: its silence starts after that.
    // (One it never took is told it once, its program running: that is no reminder.)
    let with_you = |x: &Obj| with_you(x) && !(x.b("lost") && agent.is_some());
    if list.iter().any(|x| !x.b("gaveUp") && with_you(x)) { let _ = change(co, |c| { let mut l = list_of(c); for x in l.iter_mut().filter(|x| !x.b("gaveUp") && list.iter().any(|y| y.s("key") == x.s("key") && with_you(y))) { x.put("at", now); } c.put("silent", l); true }); }
    let list: Vec<Obj> = list.into_iter().filter(|x| x.b("gaveUp") || !with_you(x)).collect();
    let due = |x: &Obj| !x.b("gaveUp") && (!(none || stopped) || x.b("lost")) && now - x.i("at") >= after;
    // Never taken, and you were told: its program at rest is given it again, later each time, until it has it.
    let retry = |x: &Obj| x.b("gaveUp") && x.b("lost") && agent.is_some() && now - x.i("at") >= after << x.i("tries").clamp(0, 6);
    if !list.iter().any(|x| due(x) || retry(x)) || super::at_limit(rows, c.at("run").s("kind"), now) { return; }
    // Its own last turn was cut off by its provider's usage limit.
    if look_of(co).turn.is_some_and(|t| crate::limits::usage::names(&t.error)) { return; }
    let over: Vec<(String, Vec<String>)> = list.iter().filter(|x| due(x) && x.i("n") >= super::MOST).map(|x| (x.t("key"), if again_since(x) { vec![] } else { flag(x) })).collect();
    let mut go = false;
    let _ = change(co, |c| {
        let mut l = list_of(c);
        for (k, ids) in &over { for x in l.iter_mut().filter(|x| x.s("key") == k) { x.put("gaveUp", true); x.put("held", c.arr("queue").iter().any(|m| m.s("id") == x.s("key"))); x.put("flagged", ids.clone()); } }
        let mut say: Vec<Obj> = vec![];
        let mut stuck = false; // still to go in
        if c.b("stopped") == stopped && !pumping(c) {
            for x in l.iter_mut().filter(|x| due(x) && list.iter().any(|y| y.s("key") == x.s("key"))) {
                x.put("n", x.i("n") + 1); x.put("at", now);
                if x.b("held") { stuck = true; x.put("go", true); } else { say.push(x.clone()); }
            }
        }
        for x in l.iter_mut().filter(|x| retry(x)) { x.put("tries", x.i("tries") + 1); x.put("at", now); x.put("go", true); }
        c.put("silent", l);
        if !stuck && say.is_empty() { return true; }
        c.put("error", "");
        if stuck {
            if c.at("news").b("failed") { let mut n = c.o("news").cloned().unwrap_or_default(); n.put("failed", false); c.put("news", n); } // task_news.rs sends it now
            go = !c.arr("queue").is_empty();
        }
        if !say.is_empty() {
            // One reminder at most in the queue: one not gone in yet is in this one.
            let mut keys: Vec<String> = c.arr("queue").iter().filter(|m| again(m)).flat_map(|m| strings(m.at("again"))).filter(|k| !say.iter().any(|x| x.s("key") == k)).collect();
            keys.extend(say.iter().map(|x| x.t("key")));
            let mut q: Vec<Value> = c.arr("queue").iter().filter(|m| !again(m)).cloned().collect();
            // Its words are written as it goes in (announce.rs).
            let (age, what) = (crate::shown::words::age(after), say.iter().map(|x| said(&item_of(x))).collect::<Vec<_>>().join("; "));
            let t = format!("Board: no turn from you for {age}. Still waiting for you: {what}");
            q.push(json!({ "id": crate::util::uuid(), "text": t, "said": t, "age": age, "items": [], "news": true, "again": keys, "at": now }));
            c.put("queue", q);
            go = true;
        }
        true
    });
    if go { kick(co); }
}
/// Is it about an event of a task (news, or a wake's), not words of yours or an agent's?
fn of_event(x: &Obj) -> bool { x.b("news") || x.arr("about").iter().any(|a| a.b("event") || a.b("words")) }
/// Every task it is about waits for you (or for someone else), in the queue, after another, or at a usage limit: nothing
/// its coordinator could be told again.
pub fn with_you(x: &Obj) -> bool {
    let waits = |t: &Obj| ["queued", "after", "asks"].contains(&t.s("stage")) || crate::notify::event_at(t) == "needs you" || crate::limits::usage::of(t).is_some();
    !x.arr("about").is_empty() && x.arr("about").iter().all(|a| find(a.s("task")).is_ok_and(|t| waits(&t)))
}
/// The same happened to its task again since (it left where it stood, and came back): that is the newer wait's to mark.
fn again_since(x: &Obj) -> bool {
    let i = x.at("item");
    i.has("trail") && find(i.s("task")).is_ok_and(|t| crate::store::trail::since(&t, i.i("trail")).iter().any(|p| news_of(p) != i.s("event")))
}
/// Told again twice, and nothing: the tasks it is about need you. News of what is no longer so is nobody's to see to.
fn flag(x: &Obj) -> Vec<String> {
    let mut ids = strings(x.at("flagged"));
    for a in x.arr("about") {
        let Ok(t) = find(a.s("task")) else { continue };
        if t.b("archivedAt") { continue; }
        let n = news_of(&t);
        let event = if a.b("event") { a.t("event") } else { as_item(a.at("words")).t("event") }; // an earlier version kept its words
        if !event.is_empty() && event != n { continue; }
        // News is of the stage it was about; a message to the coordinator waits whatever its task does meanwhile.
        let stage = if !event.is_empty() { t.t("stage") } else { String::new() };
        if update(t.s("id"), |t| { t.put("silentCo", json!({ "stage": stage })); Ok(Change::Write) }).is_ok() && !ids.iter().any(|i| i == t.s("id")) { ids.push(t.t("id")); }
    }
    ids
}
