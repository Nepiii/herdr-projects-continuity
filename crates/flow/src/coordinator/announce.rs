//! What a coordinator is told of an event and when: the one place where an announcement, a reminder and a wake are put
//! into words, as they are sent (`compose`, called by the pump in the write that takes the message up), and where what
//! could not go in before is let in or held (`sendable`). An event that waits is an item, one per time it happened: its
//! number (`id`), its task, what happened (`event`, as task_news.rs names it) and its words of then. It is said as its
//! task stands now: one that has gone on since is said in the past, with where it stands
//! (`PRJ-3 (Login fix) was ready to approve, now needs the human`). `tried`: a start for it failed; `lost`: it was typed
//! in and herdr did not say that it took it (`give_back`).
use super::co::Co;
use super::task_news::{name_of, news_of, text_of, what_of, words_of};
use crate::autopilot::care::{need_of, over};
use crate::json::*;
use crate::silent::coordinator::{item_of, list_of, with_you};
use crate::store::tasks::{find, get};

pub fn item(t: &Obj, event: &str) -> Value {
    json!({ "id": crate::util::uuid(), "trail": if t.b("trailAt") { t.i("trailAt") } else { crate::store::trail::last(t) }, "task": t.s("id"), "event": event, "name": name_of(t), "what": what_of(t, event), "said": words_of(t, event) })
}
/// An item, also of what an earlier version kept: words only (`PRJ-3 (Fix the login) is ready to approve`).
pub fn as_item(v: &Value) -> Value {
    if !v.is_string() { return v.clone(); }
    let said = text(v);
    let mut i = json!({ "id": said, "said": said });
    let Ok(t) = find(said.split(' ').next().unwrap_or("")) else { return i };
    for (what, event) in [("is ready to approve", "ready to approve"), ("needs the human", "needs you"), ("waits for someone else", "waits on others"), ("is merged", "done"), ("is done", "done"), ("failed", "failed")] {
        if let Some(name) = said.strip_suffix(what) { i["task"] = json!(t.s("id")); i["event"] = json!(event); i["what"] = json!(what); i["name"] = json!(name.trim_end()); break; }
    }
    i
}
pub fn marked(v: &Value, marks: &[&str]) -> Value { let mut i = as_item(v); for k in marks { i[*k] = json!(true); } i }
/// Is what it says still so?
fn current(i: &Value) -> bool { !i.b("task") || get(i.s("task")).is_none_or(|t| stands_at(&t, i.s("event"))) }
fn stands_at(t: &Obj, event: &str) -> bool { news_of(t) == event || (event == "done" && over(t) && t.s("stage") != "stopped") }
/// Where a task stands, in a few words.
fn now(t: &Obj) -> String {
    let n = news_of(t);
    if !n.is_empty() { return what_of(t, n); }
    if t.b("archivedAt") { return "archived".into(); }
    if crate::chat_rest::at_rest(t) { return crate::status_words::words::REST.into(); }
    match t.s("stage") { "working" => "at work", "todo" => "to do", "queued" => "queued", "after" => "waiting for another task", "stopped" => "stopped", "failed" => "at a usage limit", _ => "with the board" }.into()
}
/// What was so, in the past.
fn past(words: &str) -> String {
    for (is, was) in [("is ready to approve", "was ready to approve"), ("needs the human", "needed the human"), ("waits for someone else", "waited for someone else"), ("is merged", "was merged"), ("is done", "was done"), ("has a question", "had a question"), ("is stuck", "was stuck")] {
        if let Some(head) = words.strip_suffix(is) { return format!("{head}{was}"); }
    }
    words.into()
}
/// An item as it is said now.
pub fn say(i: &Value) -> String {
    let i = as_item(i);
    if current(&i) { return i.t("said"); }
    let t = get(i.s("task")).unwrap_or_default();
    format!("{} {}, now {}", i.s("name"), past(i.s("what")), now(&t))
}
/// A wake's reason as it is said now (`need`: what its task needed; autopilot/events.rs).
pub fn say_reason(r: &Value) -> String {
    let words = crate::autopilot::wake::reason_words(r);
    if !["done", "stuck", "approval"].contains(&r.s("why")) { return words; }
    let Some(t) = get(r.s("task")) else { return words };
    let tag = words.split(' ').next().unwrap_or("");
    if r.s("why") == "approval" { return if crate::autopilot::approval::waits(&t) { words } else { format!("{tag} waited for approval, now {}", now(&t)) }; }
    // What an earlier version kept has no `need`: it is in its words.
    let need = match r.s("need") { "" if r.s("why") == "done" => "done", "" if words.ends_with("has a question") => "asks", "" if words.ends_with("is ready to approve") => "yes", "" => "failed", n => n };
    let same = match need { "done" => over(&t), "yes" => ["plan", "approval"].contains(&t.s("stage")) && (r.s("event").is_empty() || news_of(&t) == r.s("event")), n => need_of(&t, false) == Some(n) };
    if same { return words; }
    let n = news_of(&t);
    if n == r.s("event") && !n.is_empty() && need == "asks" { return format!("{tag} {}", what_of(&t, n)); }
    format!("{}, now {}", past(&words), now(&t))
}
/// The message as it goes in now (`c` the coordinator's state, in the write that takes it up; `started`: its program was
/// started for it). None: nothing is left to say, and it is out of the queue.
pub fn compose(c: &mut Obj, m: &Value, started: bool) -> Option<Value> {
    let mut m = m.clone();
    let set = |m: &mut Value, t: String| { m["text"] = json!(t); m["said"] = json!(t); };
    if m.b("autopilot") {
        let w = c.at("autopilot").at("wake");
        if w.s("id") == m.s("id") { let t = crate::autopilot::wake::text_of(w.arr("reasons")); set(&mut m, t); }
    } else if m.at("again").is_array() {
        let (mut list, mut keys, mut said) = (list_of(c), vec![], vec![]);
        for x in list.iter_mut().filter(|x| m.arr("again").iter().any(|k| text(k) == x.s("key"))) {
            if x.b("gaveUp") { continue; } // yours to see to now
            // It waits for you now: its silence starts after that, and this reminder is none.
            if with_you(x) { x.put("n", (x.i("n") - 1).max(0)); x.put("at", crate::clock::now()); continue; }
            keys.push(x.t("key")); said.push(say(&item_of(x)));
        }
        c.put("silent", list);
        if keys.is_empty() { return take_out(c, &m); }
        m["again"] = json!(keys);
        let t = format!("{} no turn from you for {}. Still waiting for you: {}", super::task_news::WORDS, if m.b("age") { m.t("age") } else { crate::shown::words::age(crate::silent::after()) }, said.join("; "));
        set(&mut m, t);
    } else if m.b("news") {
        let items: Vec<Value> = m.arr("items").iter().map(as_item).collect();
        // No start carries news tried before of a task that waits for you, but with a new event of that task.
        let held = |i: &Value| started && i.b("tried") && waits(i) && !items.iter().any(|x| !x.b("tried") && x.at("task") == i.at("task"));
        let (stay, go): (Vec<Value>, Vec<Value>) = items.iter().cloned().partition(held);
        if !stay.is_empty() {
            let mut news = c.o("news").cloned().unwrap_or_default();
            let mut p = news.arr("pending").to_vec();
            p.extend(stay);
            news.put("pending", p);
            c.put("news", news);
        }
        if go.is_empty() { return take_out(c, &m); }
        let t = text_of(&go.iter().map(say).collect::<Vec<_>>());
        m["items"] = json!(go);
        set(&mut m, t);
    }
    Some(m)
}
/// herdr did not say that it took a message just typed in (a timeout): its events wait to be told again, with the next
/// event or as their reminder.
pub fn give_back(co: &Co, c: &mut Obj, items: &[Value], reasons: &[Value]) {
    let mut news = c.o("news").cloned().unwrap_or_default();
    let before = news.arr("pending").to_vec();
    news.put("pending", items.to_vec());
    c.put("news", news);
    super::task_news::hand_back(co, c, reasons, false);
    let run = c.at("startedAt").clone();
    let lost: Vec<Value> = c.at("news").arr("pending").iter().map(|i| { let mut i = marked(i, &["tried", "lost"]); i["run"] = run.clone(); i }).collect();
    crate::silent::coordinator::not_in(c, &lost);
    let mut news = c.o("news").cloned().unwrap_or_default();
    news.put("pending", [before, lost].concat());
    c.put("news", news);
}
fn take_out(c: &mut Obj, m: &Value) -> Option<Value> {
    let q: Vec<Value> = c.arr("queue").iter().filter(|x| x.s("id") != m.s("id")).cloned().collect();
    c.put("queue", q);
    None
}
fn waits(i: &Value) -> bool { i.b("task") && with_you(&obj(json!({ "about": [{ "task": i.at("task") }] }))) }
/// Which of the news that waits (`pending`) may go in now, and which stays. What could not go in before is started for
/// again (`gone`) only when its reminder is due (`go`, silent/coordinator.rs), or along with a new event that starts the
/// program anyway, which uses up no reminder; never for a task that waits for you: told once the program runs. What was
/// typed in and not taken goes in again in the same way, also when the program runs on since.
pub fn sendable(c: &mut Obj, pending: &[Value], gone: bool) -> (Vec<Value>, Vec<Value>) {
    let mut list = list_of(c);
    let fresh = pending.iter().any(|i| !i.b("tried"));
    let (mut say, mut stay) = (vec![], vec![]);
    for i in pending {
        let x = list.iter_mut().find(|x| x.s("key") == as_item(i).s("id"));
        let go = x.as_ref().is_some_and(|x| x.b("go"));
        let mine = gone && waits(i);
        let may = if !i.b("tried") { true } else if mine { false } else if go { !gone || x.as_ref().is_some_and(|x| !x.b("gaveUp")) } else {
            // Its two reminders used up, it starts nothing more: told once, for the first time, when its program runs.
            let over = x.as_ref().is_some_and(|x| x.i("n") >= crate::silent::MOST || x.b("gaveUp"));
            if gone || (i.b("lost") && i.at("run") == c.at("startedAt")) { fresh && !(gone && over) } else { true }
        };
        if let Some(x) = x { if go { x.put("go", false); if mine { x.put("n", (x.i("n") - 1).max(0)); } } }
        if may { say.push(i.clone()); } else { stay.push(i.clone()); }
    }
    c.put("silent", list);
    (say, stay)
}
