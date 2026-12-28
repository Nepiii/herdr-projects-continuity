//! The agent's own word that its work is finished: `report --state ready`. Only that report starts the finish line,
//! never a stop the board deduces from herdr's status or the saved conversation. The task's `ready` record is
//! `{n, at, msg, text, comp}` (`msg`: its message as one line, `text`: with its own lines, `comp`: herdr's count of finished turns when it reported); `n` counts every report of its agent (`reportSeq`, `blocked` too), so the last report wins and a
//! runner sees when a newer one came. Taken by the finish line, its `n` goes into `handled.ready`. A turn the board
//! or the human starts after it (`armedAt` later than its `at`) cancels it: the agent reports again.
use crate::json::*;

/// A `ready` report not taken yet, made in the turn that is open now.
pub fn pending(t: &Obj) -> bool {
    let r = t.at("ready");
    r.is_object() && r.i("n") > t.at("handled").i("ready") && r.i("at") >= t.i("armedAt")
}
/// A turn the board or the human starts: the report it gave before no longer stands, even in the same millisecond.
pub fn cancel(t: &mut Obj) { t.del("ready"); }
/// A stop of the turn open now was already handled (with no report, finish/turn_ended.rs: `restAt`): a `ready` after it
/// is taken at once.
pub fn stop_seen(t: &Obj) -> bool { t.i("restAt") >= t.i("armedAt").max(1) }
/// Count one more report of the task's own agent, and return its number.
pub fn next_report(t: &mut Obj) -> i64 { let n = t.i("reportSeq") + 1; t.put("reportSeq", n); n }
/// A turn ended since the agent's `ready`, and this working reading is a new one: herdr counted a turn finished in it, or
/// in the reading before it (`prev`, at rest); or the agent's state changed since the last reading that saw it working
/// (its `state_change_seq` moved on in the same terminal: a rest whose reading never came).
pub fn stopped_since(t: &Obj, agent: &Value, prev: &Value) -> bool {
    let moved = |c: &Value| !c.is_null() && c != t.at("ready").at("comp");
    let same_term = !prev.b("term") || prev.at("term") == agent.at("terminal_id");
    let changed = prev.s("status") == "working" && same_term && prev.has("seq") && agent.at("state_change_seq").is_number() && agent.i("state_change_seq") > prev.i("seq");
    moved(agent.at("completion_seq")) || (["idle", "done"].contains(&prev.s("status")) && moved(prev.at("comp"))) || changed
}
/// The turn its conversation ends in began (`began`: its last prompt, the program's own notes not counted) after the
/// `ready`: a turn after it, typed in its terminal, whatever herdr's readings missed. That report is an older turn's.
pub fn outlived(t: &Obj, began: i64) -> bool { began > t.at("ready").i("at") }
/// herdr shows the agent at rest: idle or done, or gone. herdr cannot classify every program ("unknown", as for
/// Codex): then the agent's own turn-end report, made after its `ready`, is the sign that it stopped; with no turn-end
/// hook at all (`hooked` false), its `ready` alone.
pub fn at_rest(t: &Obj, agent: Option<&Value>, ev: Option<&Value>) -> bool {
    let Some(a) = agent else { return true };
    match a.s("agent_status") {
        "working" | "blocked" => false,
        "unknown" | "" => ev.map(|e| e.i("at") >= t.at("ready").i("at")).unwrap_or(false) || (pending(t) && (t.at("hooked") == &json!(false) || stop_seen(t))),
        _ => true,
    }
}
