//! An automation's own time zone (--tz): a time of day read by Paris's clock on a machine in any zone, in winter, in
//! summer, and on the two nights the clock changes; what is refused; and what the commands say and keep.
use crate::common;
use common::*;
use serde_json::json;
use sw::automations::triggers::{next_after, parse_event, parse_schedule, say_trigger};
use sw::automations::zone::{when_in, with_zone};
use sw::json::*;
use sw::store::automations::automation;

/// A moment by UTC's clock.
fn utc(y: i32, mo: u32, d: u32, h: u32, mi: u32) -> i64 { chrono::NaiveDate::from_ymd_opt(y, mo, d).unwrap().and_hms_opt(h, mi, 0).unwrap().and_utc().timestamp_millis() }
fn paris(s: &str) -> serde_json::Value { with_zone(&parse_schedule(s).unwrap(), Some("Europe/Paris")).unwrap() }

#[test]
fn seven_in_paris_is_six_utc_in_winter_and_five_in_summer() {
    let t = paris("daily 07:00");
    assert_eq!(t, json!({ "kind": "schedule", "text": "daily 07:00", "cron": "0 7 * * *", "tz": "Europe/Paris" }));
    assert_eq!(say_trigger(&t), "daily 07:00 Europe/Paris");
    assert_eq!(next_after(&t, utc(2026, 1, 10, 0, 0), 0), utc(2026, 1, 10, 6, 0), "winter: UTC+1");
    assert_eq!(next_after(&t, utc(2026, 1, 10, 6, 0), 0), utc(2026, 1, 11, 6, 0));
    assert_eq!(next_after(&t, utc(2026, 7, 10, 0, 0), 0), utc(2026, 7, 10, 5, 0), "summer: UTC+2");
    assert_eq!(when_in(&t, utc(2026, 7, 10, 5, 0)), "Fri 10 Jul, 07:00 Europe/Paris");
    // every form of a schedule: days, and cron
    assert_eq!(next_after(&paris("mon,thu 09:00"), utc(2026, 12, 9, 12, 0), 0), utc(2026, 12, 10, 8, 0), "Thursday 10 December, 09:00 in Paris");
    assert_eq!(next_after(&paris("cron \"0 7 * * 1-5\""), utc(2026, 6, 6, 0, 0), 0), utc(2026, 6, 8, 5, 0), "Monday, 07:00 in Paris");
    // across both changes, 07:00 stays 07:00 in Paris
    assert_eq!(next_after(&t, utc(2026, 3, 28, 7, 0), 0), utc(2026, 3, 29, 5, 0), "the morning summer time starts");
    assert_eq!(next_after(&t, utc(2026, 3, 27, 7, 0), 0), utc(2026, 3, 28, 6, 0), "the day before");
    assert_eq!(next_after(&t, utc(2026, 10, 24, 7, 0), 0), utc(2026, 10, 25, 6, 0), "the morning summer time ends");
    assert_eq!(next_after(&t, utc(2026, 10, 24, 0, 0), 0), utc(2026, 10, 24, 5, 0), "the day before");
}

#[test]
fn an_hour_the_clock_skips_fires_once_an_hour_later_and_an_hour_it_repeats_fires_once() {
    // 29 March 2026: 02:00 in Paris is 03:00. 02:30 does not exist: it fires once, at 03:30 (01:30 UTC)
    let t = paris("daily 02:30");
    assert_eq!(next_after(&t, utc(2026, 3, 28, 12, 0), 0), utc(2026, 3, 29, 1, 30));
    assert_eq!(next_after(&t, utc(2026, 3, 29, 1, 30), 0), utc(2026, 3, 30, 0, 30), "and the day after, 02:30 summer time");
    // every half hour: 02:00 and 02:30 fall on 03:00 and 03:30, each one firing once
    let half = paris("cron \"*/30 * * * *\"");
    let mut at = utc(2026, 3, 29, 0, 0); // 01:00 in Paris
    let mut seen = vec![];
    for _ in 0..4 { at = next_after(&half, at, 0); seen.push(at); }
    assert_eq!(seen, [utc(2026, 3, 29, 0, 30), utc(2026, 3, 29, 1, 0), utc(2026, 3, 29, 1, 30), utc(2026, 3, 29, 2, 0)]);
    // 25 October 2026: 03:00 in Paris is 02:00 again. 02:30 happens twice: it fires the first time only
    assert_eq!(next_after(&t, utc(2026, 10, 24, 12, 0), 0), utc(2026, 10, 25, 0, 30));
    assert_eq!(next_after(&t, utc(2026, 10, 25, 0, 30), 0), utc(2026, 10, 26, 1, 30), "not again an hour later");
    let mut at = utc(2026, 10, 25, 0, 0); // 02:00 summer time
    let mut seen = vec![];
    for _ in 0..3 { at = next_after(&half, at, 0); seen.push(at); }
    assert_eq!(seen, [utc(2026, 10, 25, 0, 30), utc(2026, 10, 25, 2, 0), utc(2026, 10, 25, 2, 30)], "02:00 and 02:30 winter time are already past");
}

#[test]
fn a_zone_is_an_iana_name_for_a_time_of_day_and_none_takes_it_away() {
    let refused = |r: sw::err::Res<serde_json::Value>, re: &str| { let e = r.expect_err(re).msg; assert!(regex::Regex::new(re).unwrap().is_match(&e), "{re}: {e}"); };
    let t = paris("daily 07:00");
    assert_eq!(with_zone(&t, None).unwrap(), parse_schedule("daily 07:00").unwrap());
    refused(with_zone(&parse_schedule("every 2h").unwrap(), Some("Europe/Paris")), "for a time of day");
    refused(with_zone(&parse_event("merged", false).unwrap(), Some("Europe/Paris")), "for a schedule");
}

/// The command run in this process, in the world's repo, as the program prints it.
fn run(w: &World, args: &[&str]) -> Result<String, String> {
    let argv: Vec<String> = args.iter().map(|s| s.to_string()).collect();
    let a = sw::cli::flags::parse(&argv);
    let cmd = a.pos.first().cloned().unwrap_or_default();
    let was = std::env::current_dir().unwrap();
    std::env::set_current_dir(&w.root).unwrap();
    let r = sw::cli::flags::refuse_unknown(&cmd, &a).and_then(|_| sw::cli::tasks::command(&cmd, &a));
    std::env::set_current_dir(was).unwrap();
    r.map(|(_, said)| said).map_err(|e| e.msg)
}
fn like(text: &str, re: &str) { assert!(regex::Regex::new(re).unwrap().is_match(text), "{re}\n{text}"); }

#[test]
fn the_commands_take_tz_show_it_with_the_next_time_there_keep_it_and_refuse_an_unknown_zone() {
    let w = world();
    sw::clock::set(Some(utc(2026, 12, 9, 12, 0)));
    let ok = |args: &[&str]| run(&w, args).unwrap_or_else(|e| panic!("{args:?}: {e}"));
    let no = |args: &[&str], re: &str| { let e = run(&w, args).expect_err(re); assert!(regex::Regex::new(re).unwrap().is_match(&e), "{args:?}: {e}"); };
    for bad in ["Europe/Pariss", "europe/paris", "/usr/share/zoneinfo/Europe/Paris", "../zoneinfo/UTC", "CET-1CEST,M3.5.0,M10.5.0/3"] {
        no(&["automations", "add", "Gaps", "--prompt", "Look.", "--schedule", "daily 07:00", "--tz", bad], r"is no time zone known here\. Give its IANA name");
    }
    no(&["automations", "add", "Gaps", "--prompt", "Look.", "--when", "merged", "--tz", "Europe/Paris"], "--tz is for a schedule");
    assert!(automation("gaps").is_none(), "nothing is made");
    like(&ok(&["automations", "add", "Gaps", "--prompt", "Look.", "--schedule", "daily 07:00", "--tz", "Europe/Paris"]), r#"^Added the automation "Gaps": daily 07:00 Europe/Paris, in proj\."#);
    assert_eq!(automation("gaps").unwrap().i("nextAt"), utc(2026, 12, 10, 6, 0));
    like(&ok(&["automations"]), r"daily 07:00 Europe/Paris  ·  proj  ·  never fired  ·  next in 18h \(Thu 10 Dec, 07:00 Europe/Paris\)$");
    like(&ok(&["automations", "show", "Gaps"]), r"trigger   daily 07:00 Europe/Paris  \(next: Thu 10 Dec, 07:00 Europe/Paris\)");
    // a new schedule keeps its zone; --tz alone changes the zone; none goes back to this machine's
    ok(&["automations", "change", "Gaps", "--schedule", "daily 08:00"]);
    assert_eq!((say_trigger(automation("gaps").unwrap().at("trigger")), automation("gaps").unwrap().i("nextAt")), ("daily 08:00 Europe/Paris".to_string(), utc(2026, 12, 10, 7, 0)));
    ok(&["automations", "change", "Gaps", "--tz", "America/New_York"]); // 08:00 in New York is 13:00 UTC, still to come today
    assert_eq!(automation("gaps").unwrap().i("nextAt"), utc(2026, 12, 9, 13, 0));
    no(&["automations", "change", "Gaps", "--tz", "Mars/Olympus"], "is no time zone known here");
    ok(&["automations", "change", "Gaps", "--tz", "none"]);
    let a = automation("gaps").unwrap();
    assert_eq!(a.at("trigger"), &parse_schedule("daily 08:00").unwrap());
    like(&ok(&["automations", "show", "Gaps"]), r"trigger   daily 08:00  \(next: ");
}
