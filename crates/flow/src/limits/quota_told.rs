//! The weekly limit of a subscription told to `board.notify` (`quota atteint`): one line for each reset its messages
//! say, with the tasks it stopped. The agents of a machine hit it one after another, so the line goes out `GATHER` after
//! the first stop. A stop that says no reset sends nothing: it is on the board only. What was told is kept in the data
//! folder (`quota-told.json`).
use super::usage::{limit_in, of, provider_of, resets_at, UsageStop, WEEKLY};
use super::usage_tick::OLDEST;
use crate::json::*;
use crate::store::files::{data_dir, read_obj, write_json};
use crate::store::settings::lookup::setting_text;
use std::collections::BTreeMap;
use std::path::PathBuf;

pub const EVENT: &str = "quota atteint";
/// How long after the first stop the line waits for the others.
const GATHER: i64 = 5 * 60_000;
fn file() -> PathBuf { data_dir().join("quota-told.json") }
/// When the last one was told: the terminal bell goes by it (board/update/beat.rs).
pub fn told_at() -> i64 { read_obj(&file()).map(|r| r.values().filter_map(Value::as_i64).max().unwrap_or(0)).unwrap_or(0) }
/// An agent or a reviewer of `kind` on task `id` was cut off with `error`: the weekly limit in it is measured at once,
/// whatever becomes of the task (store/measures.rs).
pub fn measure(id: &str, kind: &str, error: &str, now: i64) {
    if limit_in(error).as_deref() != Some(WEEKLY) { return; }
    crate::store::measures::quota(&provider_of(kind), resets_at(error, now), id);
}
/// The keeper's look, once a second, one ticker at a time (keeper.rs). `rows`: the board's list (flow/live.rs).
pub fn pass(rows: &[Obj], now: i64) {
    let mut stops: Vec<(UsageStop, String)> = rows.iter().filter_map(|r| of(r).map(|u| (u, r.t("id")))).filter(|(u, _)| u.limit == WEEKLY && now - u.at < OLDEST).collect();
    stops.sort_by_key(|(u, id)| (u.at, id.clone()));
    let mut resets: BTreeMap<(i64, String), Vec<(UsageStop, String)>> = BTreeMap::new();
    for s in stops { if let Some(r) = s.0.resets_at { resets.entry((r, s.0.provider.clone())).or_default().push(s); } }
    if resets.is_empty() { return; }
    let mut told = read_obj(&file()).unwrap_or_default();
    for ((reset, provider), stops) in resets {
        let key = format!("{provider} {reset}");
        if told.has(&key) || (now < stops[0].0.at + GATHER && now < reset) { continue; }
        told.put(&key, now);
        // Kept first: what cannot be kept is not told, or it would be told every second.
        if write_json(&file(), &Value::Object(told.clone())).is_err() { return; }
        let how = setting_text("board.notify", None);
        if how == "none" || how == "bell" { continue; }
        let keys = crate::store::keys::repo_keys();
        let ids: Vec<String> = stops.iter().map(|(_, id)| crate::store::keys::say_id(id, &keys)).collect();
        let when = crate::choices_morning::paris_wall(reset).map(|t| t.format("%d/%m %H:%M").to_string()).unwrap_or_default();
        let title = format!("quota hebdomadaire {provider} atteint, reset le {when} (Paris) ; tâches arrêtées : {}", ids.join(", "));
        crate::runner::detached_sh(&how, &[("HERDR_PROJECTS_ID", String::new()), ("HERDR_PROJECTS_TITLE", title), ("HERDR_PROJECTS_EVENT", EVENT.into())]);
    }
}
