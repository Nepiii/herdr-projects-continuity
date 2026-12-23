//! The wake: one message the board puts in a coordinator's queue, typed in by the same pump as your words (so a
//! coordinator that is not running is started first, in the same conversation). It always starts with `Autopilot:`, the
//! words its rules recognise a wake by, and only the board writes them: any other message that starts so is escaped
//! (`escape`). After them only why it woke, in plain words (`Autopilot: AFS-4 finished`): its goal, limits and today's
//! counts it reads as they stand now (`autopilot show`), so they are never stale and never repeated in the chat. A
//! project coordinator's also carries its repo's brief, one line in square brackets (coordinator/brief.rs). One
//! wake in the queue at most: reasons that come while it waits merge into it; a message of yours queued, or autopilot
//! off, takes it out again.
use crate::clock::now;
use crate::json::*;

pub const WORDS: &str = "Autopilot:";
/// The words of an earlier version's wake, still in a chat's history: shown as a wake, and escaped as one.
const OLD_WORDS: &str = "Autopilot woke:";
fn starts(t: &str, w: &str) -> bool { t.get(..w.len()).map(|x| x.eq_ignore_ascii_case(w)).unwrap_or(false) }
/// Words that would pass for a wake, from anyone but the board: marked as no wake.
pub fn escape(text: &str) -> String {
    let t = text.trim_start();
    if starts(t, WORDS) || starts(t, OLD_WORDS) { format!("(not a wake) {t}") } else { text.to_string() }
}
/// Is this a wake (the chat shows it under autopilot's name)?
pub fn is_wake(text: &str) -> bool { text.starts_with(WORDS) || text.starts_with(OLD_WORDS) }
/// What the chat shows of a wake, under autopilot's name: only why it woke.
pub fn said(text: &str) -> String { text.strip_prefix(WORDS).or_else(|| text.strip_prefix(OLD_WORDS)).unwrap_or(text).trim().to_string() }
/// One reason in plain words: `Turned on`, `Regular check-in`, or the task's (`AFS-4 finished`).
pub fn reason_words(r: &Value) -> String { match r.s("why") { "on" => "Turned on".into(), "timer" => "Regular check-in".into(), _ => r.t("words") } }
/// Why, in a few plain words: "AFS-4 finished, AFS-5 is stuck". A task's event is named each time it happened.
pub fn why_words(reasons: &[Value]) -> String {
    joined(reasons, reason_words)
}
fn joined(reasons: &[Value], say: fn(&Value) -> String) -> String {
    let mut out: Vec<String> = vec![];
    for r in reasons { let w = say(r); if !w.is_empty() && (r.b("task") || !out.contains(&w)) { out.push(w); } }
    out.join(", ")
}
/// The message: the words that mark a wake, and why it woke, as its tasks stand now (coordinator/announce.rs).
pub fn text_of(reasons: &[Value]) -> String { format!("{WORDS} {}", joined(reasons, crate::coordinator::announce::say_reason)) }
/// The reasons of both. Turning on and the timer are one reason each; an event of a task is one each time it happens
/// (events.rs gives it once), and the wake says each (`why_words`).
pub fn merged(a: &[Value], b: &[Value]) -> Vec<Value> {
    let mut out: Vec<Value> = a.to_vec();
    for r in b { if r.b("task") || !out.iter().any(|x| x.s("why") == r.s("why") && !x.b("task")) { out.push(r.clone()); } }
    out
}
/// Into the coordinator's queue (its whole state `c`), as the one wake: a stopped coordinator is started by it, and a
/// start that failed before is tried again.
pub fn queue(c: &mut Obj, ap: &mut Obj, text: &str, reasons: &[Value]) {
    let id = crate::util::uuid();
    let mut q = c.arr("queue").to_vec();
    q.push(json!({ "id": id, "text": text, "said": text, "autopilot": true, "at": now() }));
    c.put("queue", q); c.put("error", ""); c.put("stopped", false);
    ap.put("wake", json!({ "id": id, "at": now(), "reasons": reasons, "text": text }));
}
fn queued<'a>(c: &'a Obj, ap: &Obj) -> Option<&'a Value> { if !ap.at("wake").is_object() || ap.at("wake").b("typedAt") { return None; } c.arr("queue").iter().find(|m| m.s("id") == ap.at("wake").s("id")) }
/// The wake still waits in the queue, untyped, and no pump is giving it to herdr: it may be taken back or written again.
pub fn waiting(c: &Obj, ap: &Obj) -> bool { queued(c, ap).is_some_and(|m| !in_hand(m)) }
/// A pump is giving the wake to herdr now: what it says may be said already.
pub fn going_in(c: &Obj, ap: &Obj) -> bool { queued(c, ap).is_some_and(in_hand) }
/// A message of the queue a pump is giving to herdr (pump.rs marks it): its words are fixed, and it is the pump's until
/// herdr answered. A pump that ended meanwhile holds nothing: the message waits, and is given again.
pub fn in_hand(m: &Value) -> bool { m.at("handing").is_object() && crate::store::files::marker_alive(m.at("handing")) }
/// Autopilot went off while its wake was given to herdr, and herdr did not take it: out of the queue, and what it was to
/// say is the board's to tell.
pub fn settle_off(co: &crate::coordinator::co::Co, c: &mut Obj) -> bool {
    let mut ap = c.o("autopilot").cloned().unwrap_or_default();
    if ap.b("on") || !waiting(c, &ap) { return false; }
    pull_back(c, &mut ap, true);
    let _ = crate::coordinator::task_news::hand_back(co, c, ap.arr("pending"), false);
    ap.put("pending", Vec::<Value>::new());
    c.put("autopilot", Value::Object(ap));
    true
}
/// A wake that waits takes in the new reasons: its words are written again.
pub fn rewrite(c: &mut Obj, ap: &mut Obj, text: &str, reasons: &[Value]) {
    let id = ap.at("wake").t("id");
    let mut q = c.arr("queue").to_vec();
    for m in q.iter_mut() { if m.s("id") == id { m["text"] = json!(text); m["said"] = json!(text); } }
    c.put("queue", q);
    if let Some(w) = ap.get_mut("wake").and_then(|w| w.as_object_mut()) { w.put("reasons", reasons.to_vec()); w.put("text", text); }
}
/// The untyped wake out of the queue again: its reasons back to waiting (`keep`), or dropped (autopilot went off).
pub fn pull_back(c: &mut Obj, ap: &mut Obj, keep: bool) -> bool {
    if !waiting(c, ap) { return false; }
    let id = ap.at("wake").t("id");
    let q: Vec<Value> = c.arr("queue").iter().filter(|m| m.s("id") != id).cloned().collect();
    c.put("queue", q);
    if keep { let back = merged(ap.arr("pending"), ap.at("wake").arr("reasons")); ap.put("pending", back); }
    ap.put("wake", Value::Null);
    true
}
/// The pump typed a wake in (`c` its state, as it writes it): counted toward today's wakes now, and the turn it starts
/// known as autopilot's. `started`: this pump started the coordinator for it, so its new run counts as at rest.
pub fn typed(c: &mut Obj, m: &Value, started: bool) {
    let mut ap = c.o("autopilot").cloned().unwrap_or_default();
    if ap.at("wake").s("id") != m.s("id") { return; }
    let at = c.i("sentAt");
    super::record::roll(&mut ap, at);
    let woke = ap.i("woke") + 1; ap.put("woke", woke);
    if started { if let Some(mk) = c.get_mut("mark").and_then(|x| x.as_object_mut()) { mk.put("rest", true); } }
    if let Some(w) = ap.get_mut("wake").and_then(|w| w.as_object_mut()) { w.put("typedAt", at); w.put("mark", c.at("mark").clone()); }
    // The turn it starts, kept past the wake's answer: a write of that turn is known as autopilot's while it lasts.
    ap.put("turn", json!({ "id": m.at("id"), "typedAt": at, "mark": c.at("mark").clone() }));
    let mut wakes = ap.arr("wakes").to_vec();
    wakes.push(json!({ "at": at, "why": why_words(ap.at("wake").arr("reasons")), "answered": Value::Null }));
    let cut = wakes.len().saturating_sub(20);
    ap.put("wakes", wakes[cut..].to_vec());
    ap.put("couldNot", "");
    if !ap.b("on") { ap.put("wake", Value::Null); } // went off while it went in
    c.put("autopilot", Value::Object(ap));
}
/// A wake typed in that its program never took (it ended first) waits in the queue again, as if not typed: not counted,
/// no turn of autopilot's. False: it is not autopilot's wake any more.
pub fn untyped(c: &mut Obj, id: &str) -> bool {
    let mut ap = c.o("autopilot").cloned().unwrap_or_default();
    if ap.at("wake").s("id") != id || !ap.b("on") { return false; }
    if ap.at("wake").b("typedAt") {
        if let Some(w) = ap.get_mut("wake").and_then(|w| w.as_object_mut()) { w.del("typedAt"); w.del("mark"); }
        let (woke, mut wakes) = (ap.i("woke"), ap.arr("wakes").to_vec());
        wakes.pop();
        ap.put("woke", (woke - 1).max(0)); ap.put("wakes", wakes); ap.put("turn", Value::Null);
        c.put("autopilot", Value::Object(ap));
    }
    true
}
/// A message of yours went into the queue (`c` as `send` writes it): a wake not typed yet waits behind you again.
pub fn yield_to_you(c: &mut Obj) {
    let Some(mut ap) = c.o("autopilot").cloned() else { return };
    if pull_back(c, &mut ap, true) { c.put("autopilot", Value::Object(ap)); }
}
