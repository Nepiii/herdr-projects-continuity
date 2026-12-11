//! Telling you of another machine's task, once: a board that hears a machine whose task newly waits for you claims
//! that event there, and the machine that wins the claim tells with its own `board.notify`. The task's machine is the
//! one place every board shares, so the claim is kept on the task, under its lock (`notice.told`). While a board of
//! another machine listens to this one and none of its own is open (`watched`), its keeper leaves its new events open for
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
    seen_now(&from);
}
/// A board of this machine that would tell is open: it asked another machine for its tasks now. While one is, this
/// machine tells its own events at once, here, whoever else listens.
pub fn board_here() { seen_now(HERE); }
const HERE: &str = "@here";
fn seen_now(key: &str) {
    let at = now();
    let _ = with_lock("notify-watchers", || {
        let mut all = read_obj(&file()).unwrap_or_default();
        if at - all.at(key).i("at") < 5_000 { return Ok(()); } // a moment ago: written already
        all.put(key, json!({ "at": at }));
        write_json(&file(), &Value::Object(all))
    });
}
/// Would a board of this machine tell another machine's events: a command, or the bell where it can ring (`can_ring`).
/// Only such a board says it listens, so one that cannot tell never holds the task's machine back.
pub fn would_tell(can_ring: bool) -> bool { let how = setting_text("board.notify", None); how != "none" && (how != "bell" || can_ring) }
/// A board of another machine listens to this one, and none of this machine's own is open to tell its events here.
pub fn watched(at: i64) -> bool {
    let all = read_obj(&file()).unwrap_or_default();
    let fresh = |w: &Value| at - w.i("at") < WATCH;
    !all.get(HERE).is_some_and(fresh) && all.iter().any(|(k, w)| k != HERE && fresh(w))
}

fn same(n: &Value, e: &Value) -> bool { n.s("event") == e.s("event") && n.s("stage") == e.s("stage") && n.i("at") == e.i("at") }
/// The door's `told` request. `events`: each one still open on its task is now `from`'s to tell, and one `from` won
/// before but has not said it told (its answer may have been lost on the way) is its own again; answers the ones it
/// holds, with the words to tell them by. `acked`: `from` told these; until then, the keeper tells one left so too
/// long (notify.rs).
pub fn door(req: &Value) -> Value {
    let from: String = crate::remote::clean(req.s("from"), "_.-").chars().take(64).collect();
    if from.is_empty() { return json!({ "ok": false, "msg": "Who tells it?" }); }
    let mut won = vec![];
    for e in req.arr("events") {
        let mut granted = false;
        let Ok(t) = update(e.s("id"), |t| {
            let n = t.at("notice");
            let again = n.b("pending") && n.s("told") == from;
            if !same(n, e) || !(n.b("open") || again) { return Ok(Change::Keep); }
            granted = true;
            if again { return Ok(Change::Keep); }
            let n = t.obj_mut("notice");
            n.del("open"); n.put("told", from.as_str()); n.put("pending", true); n.put("claimedAt", now());
            Ok(Change::Write)
        }) else { continue };
        if granted { let n = t.at("notice"); won.push(json!({ "id": t.s("id"), "title": super::told_title(&t), "event": n.at("event"), "stage": n.at("stage"), "at": n.at("at") })); }
    }
    for e in req.arr("acked") {
        let _ = update(e.s("id"), |t| {
            let n = t.at("notice");
            if !same(n, e) || !n.b("pending") || n.s("told") != from { return Ok(Change::Keep); }
            t.obj_mut("notice").del("pending");
            Ok(Change::Write)
        });
    }
    json!({ "ok": true, "told": won })
}

/// A board of this machine heard `label`'s tasks: the events open there are claimed, and the ones this machine won are
/// told here: by its command, or by the bell where the board can ring it (`can_ring`); with `none` nothing is claimed.
/// `answer` gets `toldHere`, how many were told now. `ask` is the door's `told` request on that machine.
pub fn heard(label: &str, answer: &mut Value, can_ring: bool, ask: impl Fn(&Value) -> Result<Value, Value>) -> usize {
    heard_as(&crate::util::hostname(), label, answer, can_ring, ask)
}
/// The same, from the machine named `me`. An event won is told once here (told.rs keeps which), then said told there;
/// one whose answer or whose acknowledgement was lost is claimed again at the next poll, and told only if it was not.
pub fn heard_as(me: &str, label: &str, answer: &mut Value, can_ring: bool, ask: impl Fn(&Value) -> Result<Value, Value>) -> usize {
    let mine = |n: &Value| n.b("open") || (n.b("pending") && n.s("told") == me);
    let events: Vec<Value> = answer.arr("tasks").iter().filter(|t| mine(t.at("notice")) && !t.b("archivedAt"))
        .map(|t| { let n = t.at("notice"); json!({ "id": t.at("id"), "event": n.at("event"), "stage": n.at("stage"), "at": n.at("at") }) }).collect();
    if events.is_empty() || !would_tell(can_ring) { return 0; }
    let how = setting_text("board.notify", None);
    // A machine on an older program does not know the request: it tells its own events itself, as it always did.
    let Ok(j) = ask(&json!({ "from": me, "events": events })) else { return 0 };
    let won = j.arr("told").to_vec();
    let mut told = 0;
    for e in &won {
        if !super::told::first(me, label, e) { continue; }
        told += 1;
        if how == "bell" { continue; }
        let env = [("HERDR_PROJECTS_ID", format!("{label}:{}", e.s("id"))), ("HERDR_PROJECTS_TITLE", e.t("title")), ("HERDR_PROJECTS_EVENT", e.t("event"))];
        crate::runner::detached_sh(&how, &env);
    }
    if !won.is_empty() { let _ = ask(&json!({ "from": me, "acked": won })); }
    if told > 0 { answer["toldHere"] = json!(told); }
    told
}
