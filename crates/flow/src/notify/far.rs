//! Telling you of another machine's task, once: a board that hears a machine whose task newly waits for you claims
//! that event there, and the machine that wins the claim tells with its own `board.notify`. The task's machine is the
//! one place every board shares, so the claim is kept on the task, under its lock (`notice.told`). While a board of
//! another machine listens to this one (`watched`), this machine's keeper leaves its new events open to that board for
//! `GRACE`, then tells them itself (notify.rs) (docs/other-machines.md).
use crate::clock::now;
use crate::json::*;
use crate::store::files::{data_dir, read_obj, with_lock, write_json};
use crate::store::settings::lookup::setting_text;
use crate::store::tasks::{update, Change};

/// How long a board of another machine counts as listening after it last asked for this machine's tasks.
pub const WATCH: i64 = 60_000;
/// How long a new event waits for a listening board to claim it before this machine's keeper tells it itself.
pub const GRACE: i64 = 90_000;
fn file() -> std::path::PathBuf { data_dir().join("notify-watchers.json") }

/// A board of the machine `from` asked for this machine's tasks now.
pub fn watched_by(from: &str) {
    let from: String = crate::remote::clean(from, "_.-").chars().take(64).collect();
    if from.is_empty() || from == crate::util::hostname() { return; }
    let at = now();
    let _ = with_lock("notify-watchers", || {
        let mut all = read_obj(&file()).unwrap_or_default();
        if at - all.at(&from).i("at") < 5_000 { return Ok(()); } // asked a moment ago: written already
        all.put(&from, json!({ "at": at }));
        write_json(&file(), &Value::Object(all))
    });
}
/// Would a board of this machine tell another machine's events: a command, or the bell where it can ring (`can_ring`).
/// Only such a board says it listens, so one that cannot tell never holds the task's machine back.
pub fn would_tell(can_ring: bool) -> bool { let how = setting_text("board.notify", None); how != "none" && (how != "bell" || can_ring) }
/// A board of another machine listens to this one.
pub fn watched(at: i64) -> bool { read_obj(&file()).unwrap_or_default().values().any(|w| at - w.i("at") < WATCH) }

/// The door's `told` request: each event named that is still open on its task is now `from`'s to tell. Answers the
/// ones it won, with the words to tell them by.
pub fn door(req: &Value) -> Value {
    let from: String = crate::remote::clean(req.s("from"), "_.-").chars().take(64).collect();
    if from.is_empty() { return json!({ "ok": false, "msg": "Who tells it?" }); }
    let mut won = vec![];
    for e in req.arr("events") {
        let mut granted = false;
        let Ok(t) = update(e.s("id"), |t| {
            let n = t.at("notice");
            if !n.b("open") || n.s("event") != e.s("event") || n.s("stage") != e.s("stage") || n.i("at") != e.i("at") { return Ok(Change::Keep); }
            let n = t.obj_mut("notice");
            n.del("open"); n.put("told", from.as_str());
            granted = true;
            Ok(Change::Write)
        }) else { continue };
        if granted { won.push(json!({ "id": t.s("id"), "title": super::told_title(&t), "event": t.at("notice").s("event") })); }
    }
    json!({ "ok": true, "told": won })
}

/// A board of this machine heard `label`'s tasks: the events open there are claimed, and the ones this machine won are
/// told here: by its command, or by the bell where the board can ring it (`can_ring`); with `none` nothing is claimed.
/// `answer` gets `toldHere`, how many were won. `ask` is the door's `told` request on that machine.
pub fn heard(label: &str, answer: &mut Value, can_ring: bool, ask: impl Fn(&Value) -> Result<Value, Value>) -> usize {
    heard_as(&crate::util::hostname(), label, answer, can_ring, ask)
}
/// The same, from the machine named `me`.
pub fn heard_as(me: &str, label: &str, answer: &mut Value, can_ring: bool, ask: impl Fn(&Value) -> Result<Value, Value>) -> usize {
    let events: Vec<Value> = answer.arr("tasks").iter().filter(|t| t.at("notice").b("open") && !t.b("archivedAt"))
        .map(|t| { let n = t.at("notice"); json!({ "id": t.at("id"), "event": n.at("event"), "stage": n.at("stage"), "at": n.at("at") }) }).collect();
    if events.is_empty() { return 0; }
    if !would_tell(can_ring) { return 0; }
    let how = setting_text("board.notify", None);
    // A machine on an older program does not know the request: it tells its own events itself, as it always did.
    let Ok(j) = ask(&json!({ "from": me, "events": events })) else { return 0 };
    let won = j.arr("told").to_vec();
    if how != "bell" {
        for e in &won {
            let env = [("HERDR_PROJECTS_ID", format!("{label}:{}", e.s("id"))), ("HERDR_PROJECTS_TITLE", e.t("title")), ("HERDR_PROJECTS_EVENT", e.t("event"))];
            crate::runner::detached_sh(&how, &env);
        }
    }
    if !won.is_empty() { answer["toldHere"] = json!(won.len()); }
    won.len()
}
