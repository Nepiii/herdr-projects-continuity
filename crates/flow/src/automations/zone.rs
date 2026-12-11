//! An automation's own time zone (`--tz Europe/Paris`): a schedule read by that zone's clock instead of this machine's.
//! A name is an IANA zone found among the system's zone files; `none` goes back to this machine's. Also the next
//! firing as that zone's clock says it.
use crate::err::Res;
use crate::json::*;
use crate::limits::usage::Zone;
use chrono::{Datelike, Timelike};
use std::path::Path;

/// Where the system keeps its zone files, as tz-rs looks for them.
const DIRS: &[&str] = tz::TimeZoneSettings::DEFAULT_DIRECTORIES;
fn iana_shaped(name: &str) -> bool {
    !name.is_empty() && name.split('/').all(|p| !p.is_empty() && p != "." && p != ".." && p.bytes().all(|b| b.is_ascii_alphanumeric() || b"_+-".contains(&b)))
        && name.as_bytes()[0].is_ascii_alphabetic()
}
/// The zone a name stands for: an IANA name with a zone file here, never a POSIX rule or a path.
pub(crate) fn zone_named(name: &str) -> Option<Zone> {
    if !iana_shaped(name) || !DIRS.iter().any(|d| exact_file(Path::new(d), name)) { return None; }
    tz::TimeZone::from_posix_tz(name).ok().map(Zone::Named)
}
/// `name` is a file under `dir` with each part named in this very case: a disk that ignores case (a Mac's) finds
/// `europe/paris` too, which is no zone.
fn exact_file(dir: &Path, name: &str) -> bool {
    let mut at = dir.to_path_buf();
    for part in name.split('/') {
        let Ok(list) = std::fs::read_dir(&at) else { return false };
        if !list.flatten().any(|e| e.file_name().to_str() == Some(part)) { return false; }
        at.push(part);
    }
    at.is_file()
}
/// The zone a schedule is read in: its own, else this machine's.
pub(crate) fn zone_of(trigger: &Value) -> Zone { if trigger.b("tz") { zone_named(trigger.s("tz")).unwrap_or(Zone::Here) } else { Zone::Here } }
/// --tz as typed: Some(Some(name)), Some(None) for `none`, None when not given. An unknown zone is refused.
pub fn tz_flag(flags: &Obj) -> Res<Option<Option<String>>> {
    let Some(v) = flags.get("tz") else { return Ok(None) };
    let name = if *v == json!(true) { String::new() } else { text(v).trim().to_string() };
    if name.is_empty() { crate::fail!("--tz needs a time zone, by its IANA name (Europe/Paris, America/New_York), or none for this machine's."); }
    if name.eq_ignore_ascii_case("none") { return Ok(Some(None)); }
    if zone_named(&name).is_none() { crate::fail!("\"{name}\" is no time zone known here. Give its IANA name, as in Europe/Paris or America/New_York (the case counts), or none for this machine's."); }
    Ok(Some(Some(name)))
}
/// A schedule with its zone: Some(name) puts it, None takes it away. Only a time of day has a zone: `every` counts
/// from when it was set, whatever the clock says.
pub fn with_zone(trigger: &Value, tz: Option<&str>) -> Res<Value> {
    if trigger.s("kind") != "schedule" { crate::fail!("--tz is for a schedule; something that happens on the board has no time zone."); }
    let mut t = trigger.clone();
    let o = t.as_object_mut().ok_or("no trigger")?;
    match tz {
        Some(_) if !trigger.b("cron") => crate::fail!("--tz is for a time of day (daily 07:00, mon 09:00, cron \"…\"); \"{}\" counts from when it was set, in any zone.", trigger.s("text")),
        Some(name) => { o.put("tz", name); }
        None => { o.shift_remove("tz"); }
    }
    Ok(t)
}
/// A moment as the schedule's zone says it: "Thu 10 Dec, 07:00 Europe/Paris"; this machine's own words without one.
pub fn when_in(trigger: &Value, ms: i64) -> String {
    if !trigger.b("tz") { return crate::shown::words::when(ms); }
    let Some(d) = zone_of(trigger).wall(ms) else { return String::new() };
    const DAYS: [&str; 7] = ["Sun", "Mon", "Tue", "Wed", "Thu", "Fri", "Sat"];
    const MONTHS: [&str; 12] = ["Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec"];
    format!("{} {} {}, {:02}:{:02} {}", DAYS[d.weekday().num_days_from_sunday() as usize], d.day(), MONTHS[d.month0() as usize], d.hour(), d.minute(), trigger.s("tz"))
}
