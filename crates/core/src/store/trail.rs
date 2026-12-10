//! What a task went through, kept on it (`trail`): one entry per change of what makes an event of it (its stage, its
//! failure, its merge), so that what happens between two looks of the keeper is not lost (coordinator/task_news.rs of
//! sw-flow reads it). Only of a task that names a coordinator. An entry is the task as it was, but for what is said of
//! it by name: the few fields an event is read from, and its number (`n`, from 1).
use crate::json::*;

const FIELDS: [&str; 7] = ["stage", "kind", "limitStop", "afterBlocked", "mergedAt", "syncBlocked", "dropped"];
/// The most of a failure's words an entry keeps: enough to tell a usage limit's stop from a failure.
const WORDS: usize = 4000;
fn entry(t: &Obj) -> Obj {
    let mut e: Obj = FIELDS.iter().filter(|k| t.b(k)).map(|k| (k.to_string(), t.at(k).clone())).collect();
    for k in ["failure", "prFailure"] { if t.b(k) { e.put(k, true); } }
    // Which failure, only where it makes one (limits/usage.rs).
    if t.s("stage") == "failed" {
        let cut = |s: &str| s.chars().take(WORDS).collect::<String>();
        let f = t.at("failure");
        if f.is_object() { e.put("failure", json!({ "stage": f.s("stage"), "auth": f.b("auth"), "detail": cut(f.s("detail")), "at": f.at("at") })); }
        e.put("msg", cut(t.s("msg")));
    }
    e
}
/// A change is about to be written: `t`, that was `before`.
pub fn note(before: &Obj, t: &mut Obj) {
    if !t.b("coordinator") { return; }
    // Another coordinator's from now on: what it went through before is not for that one.
    if before.b("coordinator") && before.at("coordinator") != t.at("coordinator") {
        let mut e = entry(t);
        e.put("n", last(t) + 1);
        t.put("trail", vec![Value::Object(e)]);
        return;
    }
    let mut e = entry(t);
    if e == entry(before) { return; }
    let mut list = t.arr("trail").to_vec();
    e.put("n", last(t) + 1);
    list.push(Value::Object(e));
    t.put("trail", list);
}
/// The number of its last entry (0: none).
pub fn last(t: &Obj) -> i64 { t.arr("trail").last().map(|e| e.i("n")).unwrap_or(0) }
/// The task as it was at each entry after number `n`, the oldest first (archived or not now: that is no event).
pub fn since(t: &Obj, n: i64) -> Vec<Obj> {
    let end = last(t);
    t.arr("trail").iter().filter(|e| e.i("n") > n).filter_map(|e| e.as_object()).map(|e| {
        let mut was = t.clone();
        for k in FIELDS.iter().chain(&["failure", "prFailure", "msg", "archivedAt", "trail"]) { was.del(k); }
        if e.i("n") != end { was.del("silent"); } // its agent's silence is of now (silent/agent.rs)
        was.extend(e.clone());
        was.put("trailAt", e.i("n"));
        was
    }).collect()
}
