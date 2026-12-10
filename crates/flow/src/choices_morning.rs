//! Every day at 8 in Paris, the choices to reread are told to `board.notify` (`choix à relire`, with how many) when
//! there are any. The day it was looked at is kept in the data folder (`choix-morning.json`), so each day is looked at
//! once, at the keeper's first look from 8 on, whatever restarts: an empty list then tells nothing that day.
use crate::clock::now;
use crate::json::*;
use crate::limits::usage::Zone;
use crate::store::files::{data_dir, read_obj, write_json};
use crate::store::settings::lookup::setting_text;
use std::path::PathBuf;

pub const EVENT: &str = "choix à relire";
fn file() -> PathBuf { data_dir().join("choix-morning.json") }
/// Paris as a rule: winter time, and summer time from the last Sunday of March to the last one of October.
const RULE: &str = "CET-1CEST,M3.5.0,M10.5.0/3";
/// Paris, from the system's zone files; on a machine that has none, by the rule it goes by.
fn paris() -> Option<Zone> { tz::TimeZone::from_posix_tz("Europe/Paris").or_else(|_| tz::TimeZone::from_posix_tz(RULE)).ok().map(Zone::Named) }
/// A moment by Paris's clock (also limits/quota_told.rs).
pub(crate) fn paris_wall(ms: i64) -> Option<chrono::NaiveDateTime> { paris()?.wall(ms) }
/// When the last event was sent: the terminal bell goes by it (board/update/beat.rs).
pub fn told_at() -> i64 { read_obj(&file()).map(|r| r.i("toldAt")).unwrap_or(0) }
/// Paris's day, once it is 8 there.
fn day() -> Option<String> {
    let wall = paris()?.wall(now())?;
    (wall >= wall.date().and_hms_opt(8, 0, 0)?).then(|| wall.date().to_string())
}
/// The keeper's look, once a second, one ticker at a time (keeper.rs).
pub fn pass() {
    let Some(day) = day() else { return };
    let was = read_obj(&file()).unwrap_or_default();
    if was.s("day") == day { return; }
    let n = crate::actions::reread::all().len();
    let told = if n > 0 { now() } else { was.i("toldAt") };
    // Kept first: what cannot be kept is not told, or it would be told every second.
    if write_json(&file(), &json!({ "day": day, "toldAt": told })).is_err() || n == 0 { return; }
    let how = setting_text("board.notify", None);
    if how == "none" || how == "bell" { return; }
    let title = format!("{n} choix à relire : herdr-projects choix");
    crate::runner::detached_sh(&how, &[("HERDR_PROJECTS_ID", String::new()), ("HERDR_PROJECTS_TITLE", title), ("HERDR_PROJECTS_EVENT", EVENT.into()), ("HERDR_PROJECTS_COUNT", n.to_string())]);
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn the_rule_without_zone_files_gives_the_same_paris_as_them() {
        let (rule, files) = (Zone::Named(tz::TimeZone::from_posix_tz(RULE).unwrap()), paris().unwrap());
        // Every half hour of 2026 and 2027.
        for k in 0..(730 * 48) { let ms = 1_767_225_600_000 + k * 1_800_000; assert_eq!(rule.wall(ms), files.wall(ms), "{ms}"); }
    }
}
