//! A task its provider's usage limit stopped ("You've hit your weekly limit · resets 10pm"), read from the stop message
//! the board already keeps on it: which provider, which limit, and when it resets, as a moment. The machine that owns
//! the task reads it (in the zone the message names, else its own) and puts it on the row (`usageStop`),
//! so a board elsewhere only formats the moment. Not the board's own limits (`limit.time`, `limit.tokens`: run.rs).
use crate::json::*;
use crate::store::failures::usage_error;
pub use crate::store::failures::{limit_in, names_usage_limit as names};
use chrono::{Datelike, Duration, Local, NaiveDate, NaiveDateTime, NaiveTime, TimeZone};
use std::sync::LazyLock;

/// One stop by a usage limit: the provider ("Claude"), the limit ("weekly limit"), when it resets (None: the message
/// did not say in a way the board can read) and when the task stopped.
#[derive(Clone, Debug, PartialEq)]
pub struct UsageStop { pub provider: String, pub limit: String, pub resets_at: Option<i64>, pub at: i64 }
impl UsageStop {
    pub fn json(&self) -> Value { json!({ "provider": self.provider, "limit": self.limit, "resetsAt": self.resets_at, "at": self.at }) }
}
static RESET_AT: LazyLock<regex::Regex> = LazyLock::new(|| regex::Regex::new(r"(?i)(?:\bresets?(?: at)?|\btry again at)\s+([^\n·]+)").unwrap());
static RESET_IN: LazyLock<regex::Regex> = LazyLock::new(|| regex::Regex::new(r"(?i)\btry again in\s+([^\n·]+)").unwrap());
static WHEN: LazyLock<regex::Regex> = LazyLock::new(|| regex::Regex::new(r"(?i)^(?:(mon|tue|wed|thu|fri|sat|sun)[a-z]*,?\s+)?(?:(jan|feb|mar|apr|may|jun|jul|aug|sep|oct|nov|dec)[a-z]*\.?\s+(\d{1,2})(?:st|nd|rd|th)?,?\s+(?:(\d{4}),?\s+)?)?(?:at\s+)?(\d{1,2})(?::(\d{2}))?\s*(am|pm|a\.m\.|p\.m\.)?").unwrap());
static SPAN: LazyLock<regex::Regex> = LazyLock::new(|| regex::Regex::new(r"(?i)(\d+)\s*(day|hour|hr|minute|min|second|sec)s?").unwrap());
const MONTHS: [&str; 12] = ["jan", "feb", "mar", "apr", "may", "jun", "jul", "aug", "sep", "oct", "nov", "dec"];
const DAYS: [&str; 7] = ["mon", "tue", "wed", "thu", "fri", "sat", "sun"];

/// The provider as a person names it, from the task's program: "Claude", "Codex".
pub fn provider_of(agent: &str) -> String {
    match agent { "claude" => "Claude".into(), "codex" => "Codex".into(), "" => "The agent's provider".into(), a => format!("{}{}", a[..1].to_uppercase(), &a[1..]) }
}
/// The subscription's weekly limit, as `UsageStop.limit` names it.
pub const WEEKLY: &str = "weekly limit";
/// The task's stop by a usage limit, if that is what stopped it: its agent stopped (stage `failed`, by the agent) with
/// an error that names a usage limit. Its program's own message says when the limit resets.
pub fn of(t: &Obj) -> Option<UsageStop> {
    let words = usage_error(t)?;
    let limit = limit_in(words)?;
    let at = if t.at("failure").at("at").is_number() { t.at("failure").i("at") } else { t.i("at") };
    Some(UsageStop { provider: provider_of(t.s("agent")), limit, resets_at: resets_at(words, at), at })
}
/// When the limit resets, from its message, after the moment it was written (`at`): "resets 10pm (Europe/Paris)",
/// "resets 7:20pm", "resets Nov 13, 10pm", "resets Thu 22:00", "try again at 3:45 PM", "try again in 2 hours 5 minutes".
/// A time of day is the next one after `at`, in the zone the message names, else in this machine's (the one the agent's
/// program wrote it in).
pub fn resets_at(words: &str, at: i64) -> Option<i64> {
    if let Some(c) = RESET_IN.captures(words) {
        let ms: i64 = SPAN.captures_iter(&c[1]).map(|s| { let n: i64 = s[1].parse().unwrap_or(0); let u = s[2].to_lowercase(); n * if u.starts_with('d') { 86_400_000 } else if u.starts_with('h') { 3_600_000 } else if u.starts_with('m') { 60_000 } else { 1000 } }).sum();
        if ms > 0 { return Some(at + ms); }
    }
    let c = RESET_AT.captures(words)?;
    // The zone the message names ("resets 10pm (Europe/Paris)") is the one the time is in, whatever this machine's is.
    // Named but unknown here: the time is not guessed.
    let zone = match ZONE.captures(&c[1]) {
        Some(z) => { let tz = tz::TimeZone::from_posix_tz(&z[1]).ok()?; Zone::Named(tz) }
        None => Zone::Here,
    };
    when_after(c[1].trim(), at, &zone)
}
static ZONE: LazyLock<regex::Regex> = LazyLock::new(|| regex::Regex::new(r"\(((?:[A-Z][A-Za-z_]+(?:/[A-Za-z0-9_+\-]+)+)|UTC|GMT)\)").unwrap());
/// The zone a time is in: the one a reset time's message names, else this machine's; Paris (choices_morning.rs); an
/// automation's own (automations/zone.rs).
pub(crate) enum Zone { Here, Named(tz::TimeZone) }
impl Zone {
    /// Its offset from UTC, in seconds, at a moment (ms).
    pub(crate) fn offset(&self, ms: i64) -> Option<i64> {
        match self {
            Zone::Here => Local.timestamp_millis_opt(ms).single().map(|d| d.offset().local_minus_utc() as i64),
            Zone::Named(tz) => tz.find_local_time_type(ms.div_euclid(1000)).ok().map(|t| t.ut_offset() as i64),
        }
    }
    /// The moment (ms) a wall-clock time stands for in it.
    fn moment(&self, wall: NaiveDateTime) -> Option<i64> {
        let w = wall.and_utc().timestamp();
        let guess = w - self.offset(w * 1000)?;
        Some((w - self.offset(guess * 1000)?) * 1000)
    }
    /// Its wall-clock time at a moment (ms).
    pub(crate) fn wall(&self, ms: i64) -> Option<NaiveDateTime> { chrono::DateTime::from_timestamp_millis(ms + self.offset(ms)? * 1000).map(|d| d.naive_utc()) }
}
fn when_after(words: &str, at: i64, zone: &Zone) -> Option<i64> {
    let c = WHEN.captures(words)?;
    let ampm = c.get(7).map(|m| m.as_str().to_lowercase().replace('.', ""));
    // A bare number is no time: "resets 5" says nothing the board can trust.
    if ampm.is_none() && c.get(6).is_none() { return None; }
    let mut hour: u32 = c[5].parse().ok()?;
    let minute: u32 = c.get(6).map(|m| m.as_str().parse().unwrap_or(0)).unwrap_or(0);
    match ampm.as_deref() { Some("pm") if hour < 12 => hour += 12, Some("am") if hour == 12 => hour = 0, _ => {} }
    let time = NaiveTime::from_hms_opt(hour, minute, 0)?;
    let from = zone.wall(at)?;
    let local = |d: NaiveDate| zone.moment(d.and_time(time));
    if let (Some(m), Some(d)) = (c.get(2), c.get(3)) {
        let month = MONTHS.iter().position(|x| m.as_str().to_lowercase().starts_with(x))? as u32 + 1;
        let day: u32 = d.as_str().parse().ok()?;
        let year: i32 = c.get(4).and_then(|y| y.as_str().parse().ok()).unwrap_or(from.year());
        let mut ms = local(NaiveDate::from_ymd_opt(year, month, day)?)?;
        if c.get(4).is_none() && ms < at - 86_400_000 { ms = local(NaiveDate::from_ymd_opt(year + 1, month, day)?)?; }
        return Some(ms);
    }
    let mut day = from.date();
    if let Some(w) = c.get(1) {
        let want = DAYS.iter().position(|x| w.as_str().to_lowercase().starts_with(x))? as i64;
        let ahead = (want - day.weekday().num_days_from_monday() as i64).rem_euclid(7);
        day += Duration::days(ahead);
        let ms = local(day)?;
        return Some(if ms <= at { local(day + Duration::days(7))? } else { ms });
    }
    let ms = local(day)?;
    if ms > at { return Some(ms); }
    day += Duration::days(1);
    local(day)
}
/// A row stopped by a usage limit (its machine put `usageStop` on it).
pub fn stopped(r: &Obj) -> bool { r.at("usageStop").is_object() && !r.b("archivedAt") }
