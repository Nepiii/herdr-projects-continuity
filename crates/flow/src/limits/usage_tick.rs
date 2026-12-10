//! The tasks a usage limit stopped, carried on by the board once the limit has reset (`limits.continue auto`, the
//! default), run by whoever ticks (the keeper, or an open board) on the machine that owns them: one at a time, oldest
//! stop first, the next only once the one before is seen at work again or stopped again. One stop of a provider's limit
//! that resets later holds back every task of that limit, so a limit that is still on stops one task, not all of them.
use super::usage::{of, UsageStop};
use crate::json::*;
use crate::store::settings::lookup::setting_text;

/// How long a task told to carry on may take to be seen at work before the next one goes anyway.
const SEEN_WITHIN: i64 = 10 * 60_000;
/// A little after the time the message said, so a clock a minute off does not hit the limit again.
pub const AFTER_RESET: i64 = 60_000;

/// Whether the board carries these tasks on by itself, by this machine's setting.
pub fn auto() -> bool { setting_text("limits.continue", None) != "you" }
/// A stop older than this is not carried on by itself: no usage limit lasts longer than a week, and an old one waits for
/// you (it stays in its group, with its banner line).
pub const OLDEST: i64 = 8 * 86_400_000;
/// Whether the board carries this stop on by itself: on, with a reset it could read, not older than `OLDEST`.
pub fn goes_on(u: &UsageStop, now: i64) -> bool { auto() && u.resets_at.is_some() && now - u.at < OLDEST }
/// When every stop of this limit (the same provider and limit) is over: the latest reset among them. A stop that does
/// not say when waits for you and holds back no other.
pub fn back_at(stops: &[UsageStop], provider: &str, limit: &str) -> Option<i64> {
    stops.iter().filter(|u| u.provider == provider && u.limit == limit).filter_map(|u| u.resets_at).max()
}
/// A task the board told to carry on, not yet seen at work again: the next one waits for it.
fn in_flight(r: &Obj, now: i64) -> bool {
    let c = r.at("usageContinued");
    if !c.is_object() || now - c.i("at") > SEEN_WITHIN || r.b("archivedAt") { return false; }
    let at = c.i("at");
    // Stopped again (a new stop, by the limit or else), or seen at work since: it is no longer on its way.
    if r.s("stage") == "failed" && r.at("failure").i("at") >= at { return false; } // a stop in the same millisecond is a new one
    if r.i("workedAt") > at || r.at("live").s("status") == "working" || r.at("last").i("workAt") > at { return false; }
    r.s("stage") == "working"
}
/// The one task to carry on now, if any, of every herdr session of this machine: `rows`, the board's list (flow/live.rs).
/// One at a time and oldest first across all of them: a telling in flight in any session holds every session back, and
/// a later reset of the limit in any session too.
pub fn next(rows: &[Obj], now: i64) -> Option<String> { next_of(rows, now, &|_| true) }
/// The same, the task chosen only among the rows `may` takes (every row still holds back: in flight, a later reset).
fn next_of(rows: &[Obj], now: i64, may: &dyn Fn(&Obj) -> bool) -> Option<String> {
    if rows.iter().any(|r| in_flight(r, now)) { return None; }
    let stops: Vec<(String, UsageStop)> = rows.iter().filter(|r| crate::flow::task::is_agent_task(r)).filter_map(|r| of(r).map(|u| (r.t("id"), u))).collect();
    // Told to carry on after this stop already (the board did, and it did not take): not again until its next stop. A
    // stop in the same millisecond as the telling came after it: it is a new one.
    let told = |id: &str, u: &UsageStop| rows.iter().any(|r| r.s("id") == id && r.at("usageContinued").i("at") > u.at);
    let stops: Vec<(String, UsageStop)> = stops.into_iter().filter(|(_, u)| now - u.at < OLDEST).collect();
    let all: Vec<UsageStop> = stops.iter().map(|(_, u)| u.clone()).collect();
    let mut ready: Vec<&(String, UsageStop)> = stops.iter().filter(|(id, u)| !told(id, u) && u.resets_at.is_some()).filter(|(_, u)| back_at(&all, &u.provider, &u.limit).map(|b| now >= b + AFTER_RESET).unwrap_or(false)).collect();
    ready.retain(|(id, _)| rows.iter().any(|r| r.s("id") == id && may(r)));
    ready.sort_by_key(|(id, u)| (u.at, id.clone()));
    ready.first().map(|(id, _)| id.clone())
}
/// The pass of herdr session `socket`. The next task to carry on is chosen among every session of this machine
/// (`next`): a telling in flight or a later reset in any session holds this one back. Only the session that owns the
/// task tells it (another session cannot reach its agent), so a pass of another session leaves it for that session's
/// pass. A task of a session that is gone (its socket no longer there) is never the one chosen, so it holds nobody back.
pub fn usage_tick(rows: &[Obj], socket: &str, now: i64, carry_on: &dyn Fn(&str)) {
    if !auto() { return; }
    let sock = |r: &Obj| r.at("link").t("socket");
    let mine = |r: &Obj| crate::herdr::cli::same_socket(&sock(r), socket);
    let Some(id) = next_of(rows, now, &|r| mine(r) || crate::herdr::cli::socket_exists(&sock(r))) else { return };
    if rows.iter().any(|r| r.s("id") == id && mine(r)) { carry_on(&id); }
}
