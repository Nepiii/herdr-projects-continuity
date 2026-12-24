//! The cap on automatic rounds across every reason (`review.total`): one count of the send-backs the board made by
//! itself (findings, a failed check, GitHub's checks, pull request feedback, a conflict with main), that your replies
//! and turns do not start again. Only your own `retry`, `approve --anyway` and new delegation do.
use crate::json::*;
use crate::store::settings::lookup::setting;

/// The task's count: `{ "n": <rounds>, "why": [<reason of each>, …] }`.
pub const KEY: &str = "autoRounds";
/// How many automatic rounds the task has had since you last started it again.
pub fn spent(t: &Obj) -> i64 { t.at(KEY).i("n") }
/// `review.total` for this task.
pub fn cap(t: &Obj) -> i64 { setting("review.total", Some(t)).as_i64().unwrap_or(6) }
/// The count is at `review.total`: nothing more goes back by itself, the task waits for you.
/// Also where the count kept cannot be read.
pub fn at_cap(t: &Obj) -> bool { unreadable(t) || spent(t) >= cap(t) }
fn unreadable(t: &Obj) -> bool { !t.at(KEY).is_null() && t.at(KEY).at("n").as_i64().is_none_or(|n| n < 0) }
/// The count once one more round went back for `why` (`review`, `check`, `checks`, `pr`, `conflict`, `research`): put
/// it on the task in the same write that sends the round.
pub fn bumped(t: &Obj, why: &str) -> Value {
    let mut list: Vec<Value> = t.at(KEY).arr("why").to_vec();
    list.push(json!(why));
    json!({ "n": spent(t) + 1, "why": list })
}
/// The same, written into a patch for the task.
pub fn bump(patch: &mut Obj, t: &Obj, why: &str) { patch.put(KEY, bumped(t, why)); }
/// What the task says at the cap: `6 automatic rounds reached: 3 review, 2 failed check, 1 conflict with main (review.total)`.
pub fn reached(t: &Obj) -> String {
    if unreadable(t) { return "the count of automatic rounds cannot be read: nothing goes back by itself (review.total)".into(); }
    let mut tally: Vec<(String, i64)> = vec![];
    for w in t.at(KEY).arr("why") {
        let w = text(w);
        match tally.iter_mut().find(|(k, _)| *k == w) { Some(e) => e.1 += 1, None => tally.push((w, 1)) }
    }
    let n = spent(t);
    if n == 0 { return "review.total is 0: nothing goes back by itself".into(); }
    let what = if tally.is_empty() { "no reason kept".to_string() } else { tally.iter().map(|(k, c)| format!("{c} {}", word(k))).collect::<Vec<_>>().join(", ") };
    format!("{n} automatic round{} reached: {what} ({})", if n == 1 { "" } else { "s" }, if at_cap(t) { "review.total" } else { "review.rounds" })
}
fn word(why: &str) -> &str {
    match why { "review" => "review", "check" => "failed check", "checks" => "GitHub checks", "pr" => "pull request feedback", "conflict" => "conflict with main", "research" => "research change", "fallback" => "fallback agent", "risk" => "risk review", w => w }
}
/// You started the task again (`retry`, `approve --anyway`, a new delegation): the count starts again. Not for a session
/// of an agent (who_speaks.rs).
pub fn reset(t: &mut Obj) { if crate::who_speaks::you() { t.put(KEY, Value::Null); t.del(super::session_restart::KEY); } }
