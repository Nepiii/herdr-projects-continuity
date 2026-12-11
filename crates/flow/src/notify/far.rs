//! Telling you of another machine's tasks from the board that reads them: a task there that newly waits for you (its
//! `notice`, which its own machine notes and tells by its own `board.notify`, notify.rs) is told here too, by this
//! machine's `board.notify`. Nothing is written on the other machine. What is kept here only (`notify-far.json`), by
//! machine: when this machine's boards started to follow it (their first try to read it, answered or not), and each
//! event told (the task's id, its event and the moment its machine noted it), added only, dropped only by age. So an
//! event noted since that start is told once on this machine, however many of its boards read it and in whatever order
//! their answers come (docs/other-machines.md).
use crate::clock::now;
use crate::json::*;
use crate::store::files::{data_dir, read_obj, with_lock, write_json};
use crate::store::settings::lookup::setting_text;

/// How long an event told is remembered.
const KEEP: i64 = 30 * 24 * 3_600_000;
fn file() -> std::path::PathBuf { data_dir().join("notify-far.json") }
fn key(t: &Value) -> String { format!("{} {} {}", t.s("id"), t.at("notice").s("event"), t.at("notice").i("at")) }

/// A board of this machine is about to read `label`: the first such try is when following it started.
pub fn following(label: &str) {
    if label.is_empty() { return; }
    let _ = with_lock("notify-far", || {
        let mut all = read_obj(&file()).unwrap_or_default();
        if all.at(label).at("since").is_i64() { return Ok(()); }
        all.put(label, json!({ "since": now(), "told": {} }));
        write_json(&file(), &Value::Object(all))
    });
}
/// A board of this machine read `label`'s tasks (`answer`): each event there noted since following started and not
/// yet told here is told by this machine's command, or by the bell where the board can ring it (`can_ring`: `answer`
/// gets `toldHere`, how many). Returns how many were told.
pub fn heard(label: &str, answer: &mut Value, can_ring: bool) -> usize {
    let how = setting_text("board.notify", None);
    if how == "none" || (how == "bell" && !can_ring) || label.is_empty() || !answer.at("tasks").is_array() { return 0; }
    let waiting: Vec<Value> = answer.arr("tasks").iter().filter(|t| !t.at("notice").s("event").is_empty() && !t.b("archivedAt")).cloned().collect();
    if waiting.is_empty() { return 0; }
    let at = now();
    let mut fresh = vec![];
    let _ = with_lock("notify-far", || {
        let mut all = read_obj(&file()).unwrap_or_default();
        let mut m = all.at(label).as_object().cloned().unwrap_or_default();
        if !m.at("since").is_i64() { m.put("since", at); }
        let since = m.i("since");
        let mut told = m.at("told").as_object().cloned().unwrap_or_default();
        told.retain(|_, v| at - v.as_i64().unwrap_or(0) < KEEP);
        for t in &waiting {
            let k = key(t);
            if t.at("notice").i("at") < since || told.has(&k) { continue; }
            told.put(&k, at);
            fresh.push(t.clone());
        }
        m.put("told", Value::Object(told));
        all.put(label, Value::Object(m));
        write_json(&file(), &Value::Object(all))
    });
    if how != "bell" {
        for t in &fresh {
            let env = [("HERDR_PROJECTS_ID", format!("{label}:{}", t.s("id"))), ("HERDR_PROJECTS_TITLE", t.t("title")), ("HERDR_PROJECTS_EVENT", t.at("notice").t("event"))];
            crate::runner::detached_sh(&how, &env);
        }
    }
    if !fresh.is_empty() { answer["toldHere"] = json!(fresh.len()); }
    fresh.len()
}
