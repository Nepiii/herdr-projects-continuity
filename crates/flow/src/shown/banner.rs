//! The system banner's words: one line for each incident that stops or threatens many tasks at once, said once rather
//! than on every row. A usage limit: the tasks it stopped, counted together across every machine shown, with when it is
//! back ("Claude: weekly limit · back at 22:00 · 4 tasks stopped, they continue then"). A health check of yours that has
//! failed for more than an hour, with its machine and the first line it printed ("vm-yew: boite-releve.service failed ·
//! failing since 10/11 08:10"). Pure: from rows and what each machine sent; the board and the web board draw them.
use super::ink::{Ink, Inked};
use crate::board::keys::key_name;
use crate::json::*;
use chrono::{Local, TimeZone};

/// A moment as the banner says it, in this machine's time zone: `22:00` within a day of now, `Thu 22:00` within six,
/// else `02/11 22:00`.
pub fn at_time(ms: i64, now: i64) -> String {
    let Some(d) = Local.timestamp_millis_opt(ms).single() else { return String::new() };
    let off = (ms - now).abs();
    d.format(if off < 20 * 3_600_000 { "%H:%M" } else if off < 6 * 86_400_000 { "%a %H:%M" } else { "%d/%m %H:%M" }).to_string()
}
/// When a check started failing: `10/11 08:10`.
pub fn since(ms: i64) -> String { Local.timestamp_millis_opt(ms).single().map(|d| d.format("%d/%m %H:%M").to_string()).unwrap_or_default() }
/// What the row of a task a usage limit stopped says: the limit, and when it goes on.
pub fn row_line(u: &Value, now: i64) -> String {
    let what = format!("Stopped by {}'s {}", u.s("provider"), u.s("limit"));
    match u.at("resetsAt").as_i64() {
        Some(at) if at > now => format!("{what} · {} {}", if u.b("auto") { "continues after" } else { "resets at" }, at_time(at, now)),
        Some(at) => format!("{what} · reset at {}", at_time(at, now)),
        None => format!("{what} · its reset time was not said"),
    }
}
fn plural(n: usize, one: &str) -> String { if n == 1 { format!("1 {one}") } else { format!("{n} {one}s") } }
/// One line per usage limit, from every row shown: the rows its machine marked `usageStop`, grouped by provider and
/// limit, on every machine. It is back at the latest reset among them (a task that hit it again after a reset holds the
/// others back: limits/usage_tick.rs), unknown while none says; the soonest back first. "They continue then" only when
/// the board carries every one of them on (`auto`: limits/usage_tick.rs `goes_on`).
pub fn limit_lines(rows: &[&Obj], now: i64) -> Vec<Inked> {
    let mut groups: Vec<(String, String, Vec<&Obj>)> = vec![];
    for r in rows.iter().copied().filter(|r| crate::limits::usage::stopped(r)) {
        let u = r.at("usageStop");
        let (p, l) = (u.t("provider"), u.t("limit"));
        match groups.iter_mut().find(|g| g.0 == p && g.1 == l) { Some(g) => g.2.push(r), None => groups.push((p, l, vec![r])) }
    }
    let back = |rs: &[&Obj]| -> Option<i64> { rs.iter().filter_map(|r| r.at("usageStop").at("resetsAt").as_i64()).max() };
    let mut groups: Vec<(String, String, Option<i64>, Vec<&Obj>)> = groups.into_iter().map(|(p, l, rs)| (p, l, back(&rs), rs)).collect();
    groups.sort_by_key(|g| g.2.unwrap_or(i64::MAX));
    groups.into_iter().map(|(provider, limit, reset, rs)| {
        let n = rs.len();
        let auto = rs.iter().all(|r| r.at("usageStop").b("auto"));
        let stopped = plural(n, "task");
        let you = format!("{stopped} stopped, {} for your {}", if n == 1 { "it waits" } else { "they wait" }, key_name("yes"));
        let tail = match reset {
            Some(at) if at > now => format!("back at {} · {}", at_time(at, now), if auto { format!("{stopped} stopped, {} then", if n == 1 { "it continues" } else { "they continue" }) } else { you }),
            Some(at) => format!("back since {} · {}", at_time(at, now), if auto { format!("{stopped} stopped, continuing one at a time") } else { you }),
            None => format!("its reset time was not said · {you}"),
        };
        Inked::of(format!("{provider}: {limit}"), Ink::Queue).bold().add(Inked::of(format!(" · {tail}"), Ink::Queue))
    }).collect()
}
/// One line per health check failing for more than an hour, for each machine shown: `(its name, what it sent)`.
pub fn health_lines(machines: &[(String, Vec<Value>)]) -> Vec<Inked> {
    machines.iter().flat_map(|(name, list)| list.iter().map(move |h| {
        // What it printed, where that says something by itself; a single word ("failed", "inactive") after its command.
        let line = crate::shown::words::clean(h.s("line"));
        let said = if line.is_empty() { format!("{} fails", h.s("cmd")) } else if !line.contains(' ') { format!("{}: {line}", h.s("cmd")) } else { line };
        Inked::of(format!("{name}: "), Ink::Red).bold().add(Inked::of(format!("{said} · failing since {}", since(h.i("since"))), Ink::Red))
    })).collect()
}
