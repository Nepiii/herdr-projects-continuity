//! An agent that stopped to wait for the human: the end of that turn is not a finish, so no check, no review, no push
//! and no merge follow it. The agent says that it waits with `report --state blocked`, in the turn it then ends; a
//! `ready` after it replaces it (the last report wins). Its stop reaches the board twice, in no fixed order (herdr sees
//! the pane at rest; the agent's own turn-end report): either one only marks the turn handled.
use crate::agents::read_turn::Turn;
use crate::clock::now;
use crate::json::*;
use crate::research::keep_report;
use crate::store::tasks::{update_wait, Change, Task};

/// Does this stop leave the task waiting for the human? Only its agent's last report says so: a `blocked` that no
/// `ready` came after (flow/ready.rs), on a task that still waits.
pub fn waits(t: &Task) -> bool { t.s("stage") == "asks" && (t.b("selfBlocked") || t.at("blocked").b("at")) }
/// The turn is handled and the task waits, with the kind and the words its agent gave. A report that is there already
/// gets its link: an interim report can be read while the task waits.
pub fn stay(id: &str, was: &Task, turn: Option<&Turn>, seen: Obj, session: &str) {
    let _ = update_wait(id, 10000, |t| {
        if !waits(t) || ["reportSeq", "blocked", "armedAt", "session", "link"].iter().any(|key| t.at(key) != was.at(key)) {
            return Ok(Change::Keep);
        }
        let report = keep_report(t, || crate::review_page::artifact_base(id));
        super::work_note::asked(t);
        let h = t.obj_mut("handled");
        for (k, v) in seen { h.insert(k, v); }
        h.put("at", now());
        if let Some(turn) = turn { h.put("msg", turn.id.clone()); h.put("pos", turn.pos); }
        for k in ["selfBlocked", "turnBy", "expectedWake"] { t.put(k, Value::Null); }
        t.put("turnOpen", false);
        if let Some(turn) = turn { if !turn.said.is_empty() { t.put("said", turn.said.clone()); } if let Some(f) = &turn.file { t.put("transcript", f.display().to_string()); } }
        if !session.is_empty() { t.put("session", session); }
        if let Some(r) = &report { if !(t.at("report").is_object() && t.at("report").at("file") == r.at("file") && t.at("report").at("link") == r.at("link")) { t.put("report", r.clone()); } }
        Ok(Change::Write)
    });
}
