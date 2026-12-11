//! When each other machine stopped answering and when it answered again, as the boards and `herdr-projects machines`
//! saw it: one file of the data folder (`machine-outages.json`), shared by every board and the command. Only what was
//! asked is known: while nothing asks a machine (no board open), nothing is noted.
use crate::json::*;
use crate::store::files::{data_dir, read_obj, with_lock, write_json};
use std::path::PathBuf;

/// How many ended outages are kept for each machine, the latest last.
const KEPT: usize = 10;
fn file() -> PathBuf { data_dir().join("machine-outages.json") }
/// A machine was asked: `why` is None when it answered with its tasks, else its line (`cannot connect (…)`). The first
/// failure after an answer opens an outage; the first answer after failures ends it.
pub fn note(label: &str, why: Option<&str>) {
    if label.is_empty() { return; }
    let now = crate::clock::now();
    // Nothing new: it answers as before (its last answer noted within the minute), or is still down for the same reason.
    let was = of(label);
    let same = match why { None => !was.at("down").is_object() && was.b("lastOk") && (now - was.i("lastOk")).abs() < 60000, Some(w) => was.at("down").is_object() && was.at("down").s("why") == w };
    if same { return; }
    let _ = with_lock("machine-outages", || {
        let mut all = read_obj(&file()).unwrap_or_default();
        let mut m = all.get(label).and_then(|v| v.as_object()).cloned().unwrap_or_default();
        let down = m.at("down").clone();
        match why {
            None => {
                if down.is_object() {
                    let mut past: Vec<Value> = m.arr("past").to_vec();
                    past.push(json!({ "from": down.i("from"), "to": now, "why": down.t("why") }));
                    let cut = past.len().saturating_sub(KEPT);
                    m.put("past", past.split_off(cut));
                    m.put("down", Value::Null);
                }
                m.put("lastOk", now);
            }
            Some(w) if !down.is_object() => { m.put("down", json!({ "from": now, "why": w, "seen": m.i("lastOk") })); }
            Some(w) => { if let Some(d) = m.get_mut("down").and_then(|d| d.as_object_mut()) { d.put("why", w); } }
        }
        all.put(label, Value::Object(m));
        write_json(&file(), &Value::Object(all))
    });
}
/// What is noted of a machine: `{lastOk, down: {from, why, seen} | null, past: [{from, to, why}]}` (empty: never asked).
pub fn of(label: &str) -> Value { read_obj(&file()).unwrap_or_default().at(label).clone() }
/// A length of time, short: `40s`, `12m`, `3h05`, `2d4h`.
pub fn span(ms: i64) -> String {
    let s = (ms / 1000).max(0);
    if s < 60 { format!("{s}s") } else if s < 3600 { format!("{}m", s / 60) } else if s < 86400 { format!("{}h{:02}", s / 3600, s % 3600 / 60) } else { format!("{}d{}h", s / 86400, s % 86400 / 3600) }
}
/// A moment as the lines say it: `14:32` today, `10/12 14:32` another day (this machine's time zone).
pub fn when(ms: i64, now: i64) -> String {
    use chrono::{Local, TimeZone};
    let (Some(t), Some(n)) = (Local.timestamp_millis_opt(ms).single(), Local.timestamp_millis_opt(now).single()) else { return String::new() };
    if t.date_naive() == n.date_naive() { t.format("%H:%M").to_string() } else { t.format("%d/%m %H:%M").to_string() }
}
/// What `herdr-projects machines` says of a machine's outages, under its line: the open one, then the last few.
pub fn lines(noted: &Value, now: i64) -> Vec<String> {
    let mut out = vec![];
    let d = noted.at("down");
    if d.is_object() {
        let seen = if d.i("seen") > 0 { format!("; last answered at {}", when(d.i("seen"), now)) } else { String::new() };
        out.push(format!("no answer since {} ({}){seen}", when(d.i("from"), now), span(now - d.i("from"))));
    }
    let past = noted.arr("past");
    if !past.is_empty() {
        let shown: Vec<String> = past.iter().rev().take(3).map(|p| format!("{} → {} ({})", when(p.i("from"), now), when(p.i("to"), now), span(p.i("to") - p.i("from")))).collect();
        out.push(format!("last outages: {}", shown.join(", ")));
    }
    out
}
