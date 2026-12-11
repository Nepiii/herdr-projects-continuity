//! Telling you of another machine's tasks from the board that reads them: a task there that newly waits for you (its
//! `notice`, which its own machine notes and tells by its own `board.notify`, notify.rs) is told here too, by this
//! machine's `board.notify`. Nothing is written on the other machine: which events were told is kept here only
//! (`notify-far.json`, by machine: the task's id, its event and the moment its machine noted it), so two boards of this
//! machine tell each event once, and what was already so when a machine is first heard is not told
//! (docs/other-machines.md).
use crate::json::*;
use crate::store::files::{data_dir, read_obj, with_lock, write_json};
use crate::store::settings::lookup::setting_text;

fn file() -> std::path::PathBuf { data_dir().join("notify-far.json") }
fn key(t: &Value) -> String { format!("{} {} {}", t.s("id"), t.at("notice").s("event"), t.at("notice").i("at")) }

/// A board of this machine read `label`'s tasks (`answer`): each event there not yet told here is told by this
/// machine's command, or by the bell where the board can ring it (`can_ring`: `answer` gets `toldHere`, how many).
/// Returns how many were told.
pub fn heard(label: &str, answer: &mut Value, can_ring: bool) -> usize {
    let how = setting_text("board.notify", None);
    if how == "none" || (how == "bell" && !can_ring) || label.is_empty() || !answer.at("tasks").is_array() { return 0; }
    let now: Vec<(String, Value)> = answer.arr("tasks").iter().filter(|t| !t.at("notice").s("event").is_empty() && !t.b("archivedAt")).map(|t| (key(t), t.clone())).collect();
    let mut fresh = vec![];
    let _ = with_lock("notify-far", || {
        let mut all = read_obj(&file()).unwrap_or_default();
        let first = !all.has(label);
        let seen: Vec<String> = all.at(label).as_array().map(|a| a.iter().map(text).collect()).unwrap_or_default();
        if !first { fresh = now.iter().filter(|(k, _)| !seen.contains(k)).map(|(_, t)| t.clone()).collect(); }
        // Only what stands there now is kept: an event that comes back is noted anew there, at another moment.
        all.put(label, json!(now.iter().map(|(k, _)| k.clone()).collect::<Vec<_>>()));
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
