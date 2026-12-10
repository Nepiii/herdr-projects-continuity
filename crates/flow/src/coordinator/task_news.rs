//! The board tells a coordinator what happens to the tasks that name it (their `coordinator` field: the coordinator that
//! added them), while its autopilot is on (off, it is told nothing: the human sees it all on the board): ready to
//! approve, needs you, waits for someone else, failed, merged, done (or dropped, with its reason). One short message
//! (`Board: PRJ-3 (Login fix) is ready to approve`), so it never has to wait for a task or look again and again. A task that names no coordinator tells nobody. An event an autopilot wake
//! says (`taken`) is not said here too.
//! Once a second, from the keeper's tick, after autopilot's: what each task is now is kept (`news.seen` in its state),
//! the first look only takes note (but of what its conversation added since), and a change is told once. A coordinator that is closed or stopped is started by the
//! message, as by a wake; one in a turn gets it after that turn, behind a message of yours; news that comes meanwhile
//! joins it: one such message in its queue at most. A start that failed is tried again at the next event.
use super::announce;
use super::co::Co;
use super::state::{all, change, pumping};
use crate::autopilot::record::key_of;
use crate::autopilot::wake::in_hand;
use crate::herdr::Herdr;
use crate::json::*;
use crate::store::tasks::one_line;
use crate::store::trail;

pub const WORDS: &str = "Board:";
/// The words of an earlier version's message, still in a chat's history.
const OLD_WORDS: &str = "Board news:";
/// What a task is now, of the changes worth telling: "ready to approve", "needs you", "waits on others" (its agent
/// waits for someone who is not the human), "failed", "done", or "".
pub fn news_of(t: &Obj) -> &'static str {
    if t.b("archivedAt") { return ""; }
    if t.s("stage") == "done" || t.b("mergedAt") { return "done"; }
    if t.s("stage") == "asks" && t.s("kind") == "other" { return "waits on others"; } // no notification, but news
    crate::notify::event_at(t) // not its silent coordinator's mark: no news for that coordinator
}
/// What herdr says of its program: not there (closed, stopped), at rest or not, or no answer (try again next tick).
#[derive(Clone, Copy, PartialEq)]
enum Seen { Gone, Rest(bool), Unknown }
/// Does this task name this coordinator, in this herdr session? (`main`, `project:x` are said alike in every session:
/// the one it was added in, else the one its agent runs in, tells them apart.)
pub fn names(co: &Co, t: &Obj) -> bool {
    if t.b("host") || t.s("coordinator") != key_of(co) { return false; }
    let session = if t.b("coordinatorSocket") { t.s("coordinatorSocket") } else { t.at("link").s("socket") };
    session.is_empty() || crate::herdr::cli::same_socket(session, &co.socket)
}
/// Autopilot took these events for a wake (`c` the coordinator's whole state, in the write that takes them): the board's
/// look at the same tasks finds them told, whatever becomes of autopilot and of the tasks meanwhile.
pub fn taken(c: &mut Obj, reasons: &[Value]) {
    let mut news = c.o("news").cloned().unwrap_or_default();
    let mut list = news.o("taken").cloned().unwrap_or_default();
    for r in reasons.iter().filter(|r| r.b("event")) { let mut of = all_of(list.get(r.s("task")).unwrap_or(&Value::Null)); of.push(r.t("event")); list.put(r.s("task"), of); }
    if list.is_empty() { return; }
    news.put("taken", list);
    c.put("news", news);
}
/// The events a wake took of one task (an earlier version kept the last one only).
fn all_of(v: &Value) -> Vec<String> { if v.is_string() { vec![text(v)] } else { strings(v) } }
/// Another reason to wake for an event that was told already (a task ready to approve, then its merge failed): the wake
/// has it to say, the board has no event to tell again.
pub fn unless_told(c: &Obj, reasons: &mut [Value]) {
    let news = c.at("news");
    for r in reasons.iter_mut().filter(|r| r.b("event")) {
        let (id, event) = (r.t("task"), r.t("event"));
        // It left and came back since the board's own look: that is a new one.
        let again = || crate::store::tasks::get(&id).is_some_and(|t| trail::since(&t, news.at("read").i(&id)).iter().any(|p| news_of(p) != event));
        if news.at("seen").s(&id) == event && !again() { r["event"] = json!(""); r["news"] = json!(""); }
    }
}
/// Can a message start it here (as `coordinator tell` would)?
pub fn startable(co: &Co, c: &Obj) -> bool { super::requests::known(co).is_ok() && (c.b("run") || c.b("pick") || super::who::choice_of(co).is_some()) }
pub fn words_of(t: &Obj, news: &str) -> String {
    format!("{} {}", name_of(t), what_of(t, news))
}
/// The task as it is named: `PRJ-3 (Fix the login)`.
pub fn name_of(t: &Obj) -> String {
    let tag = crate::store::keys::say_id(t.s("id"), &crate::store::keys::repo_keys());
    let title = one_line(t.s("title"), 60);
    if title.is_empty() { tag } else { format!("{tag} ({title})") }
}
/// What happened, without its task.
pub fn what_of(t: &Obj, news: &str) -> String {
    let dropped = format!("was dropped: {}", one_line(t.at("dropped").s("msg"), 160));
    let dropped_waits = format!("{dropped}; it waits for the human to end it (finish) or to write to it");
    let what = match news { "done" if t.at("dropped").is_object() => dropped.as_str(), "needs you" if t.at("dropped").is_object() => dropped_waits.as_str(), "done" if t.b("mergedAt") => "is merged", "done" => "is done", "failed" => "failed", "needs you" => "needs the human", "waits on others" => "waits for someone else", _ => "is ready to approve" };
    // A risky one says the verdict of its risk review, and the effort that judged it (finish/risk_review.rs).
    let risk = if what == "is ready to approve" && t.s("stage") == "approval" { crate::finish::risk_review::said(t) } else { String::new() };
    if risk.is_empty() { what.into() } else { format!("{what} ({risk})") }
}
/// The message: its words, then each piece of news.
pub fn text_of(items: &[String]) -> String { format!("{WORDS} {}.", items.join("; ")) }
/// The news message waiting in the queue takes these in.
fn join(m: &mut Value, more: &[Value]) {
    if more.is_empty() { return; }
    let mut items = m.arr("items").to_vec();
    items.extend(more.iter().cloned());
    let t = text_of(&items.iter().map(announce::say).collect::<Vec<_>>());
    m["items"] = json!(items); m["text"] = json!(t); m["said"] = json!(t);
}
/// Is this message the board's news (the chat shows it under the board's name)?
pub fn is_news(text: &str) -> bool { text.starts_with(WORDS) || text.starts_with(OLD_WORDS) }
/// Reasons of a wake that will not go out (autopilot off, its hours or limits, a start that failed): what they say of the
/// tasks that name this coordinator is told here instead, but with autopilot off they are let go at the next look
/// (`silent`). `c`: its whole state. Given back: the reasons left.
pub fn hand_back(co: &Co, c: &mut Obj, reasons: &[Value], failed: bool) -> Vec<Value> {
    let mut news = c.o("news").cloned().unwrap_or_default();
    let mut items = news.arr("pending").to_vec();
    let mut left = vec![];
    for r in reasons {
        let Some(t) = crate::store::tasks::get(r.s("task")).filter(|t| ["done", "stuck", "approval"].contains(&r.s("why")) && names(co, t)) else { left.push(r.clone()); continue };
        // As it was when it happened (`item`, kept with the reason: the task may have gone on since).
        let n = news_of(&t);
        let i = if r.has("news") { if r.b("item") && r.b("news") { r.at("item").clone() } else if r.b("news") { announce::as_item(r.at("news")) } else { continue } } else if n.is_empty() { continue } else { announce::item(&t, n) };
        items.push(if failed { announce::marked(&i, &["tried"]) } else { i });
    }
    if left.len() == reasons.len() && !failed { return left; }
    news.put("pending", items);
    news.put("failed", failed); // an event of now is also a reason to try a start again
    c.put("news", news);
    left
}
/// A news message in the queue, not a reminder (silent/coordinator.rs) and not being typed in.
fn waiting_news(m: &Value) -> bool { m.b("news") && m.at("again").is_null() && !in_hand(m) }
/// Autopilot is off: nothing is told, and news that waited is let go (its reminders are: silent/coordinator.rs).
fn silent(c: &mut Obj, mut news: Obj) -> bool {
    let q: Vec<Value> = c.arr("queue").iter().filter(|m| !waiting_news(m)).cloned().collect();
    news.put("pending", Vec::<Value>::new());
    news.put("failed", false);
    c.put("queue", q);
    c.put("news", Value::Object(news));
    true
}
/// Every coordinator of this herdr session, against the board as it stands (`board`: its tasks).
pub fn news_tick(socket: &str, board: &[Obj]) { for co in all(socket) { tick(&co, board); } }
fn tick(co: &Co, board: &[Obj]) {
    let mut state = super::state::get(co);
    if state.as_ref().is_some_and(|c| c.at("autopilot").at("wake").is_object() && !c.at("autopilot").b("on")) {
        let _ = change(co, |c| crate::autopilot::wake::settle_off(co, c));
        state = super::state::get(co);
    }
    let known = state.is_some();
    let c = state.unwrap_or_default();
    let taken = c.at("news").o("taken").cloned().unwrap_or_default();
    let first = !c.at("news").at("seen").is_object();
    let seen = c.at("news").o("seen").cloned().unwrap_or_default();
    // How far each task's trail was read (store/trail.rs).
    let read = c.at("news").o("read").cloned().unwrap_or_default();
    let (mut next, mut reads) = (Obj::new(), Obj::new());
    let mut fresh: Vec<Value> = vec![];
    for t in board.iter().filter(|t| names(co, t)) {
        let (id, mut n) = (t.s("id"), news_of(t));
        // At the first look, only a task this conversation added is news: what it was given before it is taken note of.
        let its_own = t.b("coordinatorSocket") && c.b("since") && t.i("created") >= c.i("since");
        // What it went through since the last look, then what it is now.
        let mut events: Vec<(&str, Value)> = vec![];
        let mut was = seen.t(id);
        let passed = trail::since(t, read.i(id));
        for p in &passed { let e = news_of(p); if !e.is_empty() && e != was { events.push((e, announce::item(p, e))); } was = e.into(); }
        if t.b("archivedAt") { n = passed.last().map(news_of).unwrap_or(""); } // no event; kept as it was
        else if !n.is_empty() && n != was { events.push((n, announce::item(t, n))); }
        for x in all_of(taken.get(id).unwrap_or(&Value::Null)) { if let Some(i) = events.iter().rposition(|(e, _)| x == *e) { events.remove(i); } } // a wake's to say
        if !first || its_own { fresh.extend(events.into_iter().map(|(_, w)| w)); }
        if trail::last(t) > 0 { reads.put(id, trail::last(t)); }
        if t.b("archivedAt") && passed.is_empty() { continue; }
        next.put(id, n);
    }
    for (id, n) in &read { if !reads.contains_key(id) { reads.insert(id.clone(), n.clone()); } }
    // Off the board (archived): kept as it was, so that one brought back is not told again.
    for (id, n) in &seen { if !next.contains_key(id) && !text(n).is_empty() { next.insert(id.clone(), n.clone()); } }
    // Its message waits in the queue and its program could not be started: held again until the next event.
    let failed = |c: &Obj| c.b("error") && !pumping(c) && c.arr("queue").iter().any(|m| m.b("news"));
    // What waits to be told, of its state `c`: what waited, what could not go in, and what is new.
    let waits = |c: &Obj| -> Vec<Value> {
        let held = c.arr("queue").iter().filter(|m| failed(c) && m.b("news") && m.at("again").is_null()).flat_map(|m| m.arr("items").iter().map(|i| announce::marked(i, &["tried"])).collect::<Vec<_>>());
        c.at("news").arr("pending").iter().cloned().chain(held).chain(fresh.iter().cloned()).collect()
    };
    // Autopilot off: what happens is taken note of, and told to nobody (the human sees it on the board).
    let on = c.at("autopilot").b("on");
    let pending = if on { waits(&c) } else { vec![] };
    let queued = c.arr("queue").iter().any(waiting_news) || !c.at("news").arr("pending").is_empty();
    // The first look of one that has a state is kept even when no task names it: the first to do so is news.
    if next == seen && reads == read && pending.is_empty() && taken.is_empty() && !(first && known) && (on || !queued) { return; }
    let on_board: std::collections::HashSet<&str> = board.iter().map(|t| t.s("id")).collect();
    let kept = |id: &str| on_board.contains(id) || crate::store::tasks::get(id).is_some_and(|t| names(co, &t));
    next.retain(|id, _| kept(id));
    reads.retain(|id, _| kept(id));
    // Only now is herdr asked: there is news to give.
    let at_rest = if pending.is_empty() { Seen::Unknown }
        else if !c.b("pane") || c.b("stopped") { Seen::Gone }
        else { match Herdr::new(Some(co.socket.clone())).agent_get(c.s("pane")) {
            Ok(Some(a)) => Seen::Rest(["idle", "done"].contains(&a.s("agent_status"))),
            Ok(None) => Seen::Gone,
            Err(_) => Seen::Unknown, // a timeout, herdr busy: the news waits for the next look
        } };
    let can = at_rest != Seen::Gone || startable(co, &c);
    let mut kick = false;
    let _ = change(co, |c| {
        // Read again: while herdr was asked, autopilot may have handed more over, or gone off.
        let (pending, failed, on) = (waits(c), failed(c), c.at("autopilot").b("on"));
        let mut news = c.o("news").cloned().unwrap_or_default();
        news.put("seen", Value::Object(next.clone()));
        news.put("read", Value::Object(reads.clone()));
        news.del("taken");
        if !on { return silent(c, news); }
        let mut q = c.arr("queue").to_vec();
        if failed { q.retain(|m| !m.b("news")); news.put("failed", true); }
        let tried = news.b("failed") && fresh.is_empty();
        let mut left = pending.clone();
        let (mut held, mut sent) = (false, false);
        // A message of yours, or a wake, goes first: in the queue, or typed in and its turn not over.
        let before = q.iter().any(|m| !m.b("news")) || (on && c.at("autopilot").at("wake").is_object());
        let go = match at_rest { Seen::Rest(r) => r, Seen::Gone => can && !tried && !c.b("want"), Seen::Unknown => false };
        if !can { left.clear(); } // no coordinator can run here: it reads the board when one does
        else if q.iter().any(|m| m.b("news") && in_hand(m)) {} // what comes while one goes in is the next one's
        else {
            let waiting = q.iter().position(|m| m.b("news") && m.at("again").is_null()); // it takes the new news in
            if (go && !before) || waiting.is_some() {
                let (say, out) = announce::sendable(c, &pending, at_rest == Seen::Gone);
                held = !out.is_empty();
                left = out;
                if let Some(i) = waiting { join(&mut q[i], &say); }
                else if !say.is_empty() {
                    let t = text_of(&say.iter().map(announce::say).collect::<Vec<_>>());
                    q.push(json!({ "id": crate::util::uuid(), "text": t, "said": t, "items": say, "news": true, "at": crate::clock::now() }));
                    sent = true;
                }
            }
        }
        // Its program is started (words of yours still waiting go in first, the news after their turn).
        if go && !q.is_empty() && (sent || (at_rest == Seen::Gone && !held) || left.is_empty()) { news.put("failed", false); c.put("error", ""); c.put("stopped", false); kick = true; }
        if held { news.put("failed", true); } // what stays is still what could not go in
        news.put("pending", left);
        c.put("queue", q);
        c.put("news", Value::Object(news));
        true
    });
    if kick { super::requests::kick(co); }
}
