//! `retry` on a review that stopped while its reviewer showed a dialog: started again when no reviewer is left. One
//! that is still there with its dialog is said, never closed: the human answers it.
use super::shared::{say, Said};
use crate::err::Res;
use crate::flow;
use crate::json::*;
use crate::runner::{runner_alive, spawn_runner};
use crate::store::tasks::{update, Change, Task};

/// The review stopped twice (hook/lost.rs): a retry reviews again, with nothing for its agent to fix.
pub fn failed(t: &Task) -> bool { t.s("stage") == "failed" && t.at("failure").s("title") == crate::hook::REVIEW_LOST }
/// None: the task is not at a reviewer's dialog.
pub fn retry(cur: &Task) -> Res<Option<Said>> {
    if cur.s("stage") != "reviewneeds" { return Ok(None); }
    let id = cur.s("id");
    let pane = cur.at("link").at("reviewer").s("pane");
    // herdr that cannot say is an error here: a reviewer it may still have is not started over.
    if !pane.is_empty() && flow::task::h(cur).agent_get(pane)?.is_some() { crate::fail!("{id}: its reviewer is still there and shows a dialog. Open it and answer: the review goes on by itself. Nothing was closed or started."); }
    flow::live::assert_live(cur)?;
    let t = update(id, |t| {
        if t.s("stage") != "reviewneeds" || runner_alive(t) { crate::fail!("{id} is busy. Try again in a moment."); }
        t.put("stage", "checking"); t.put("msg", ""); t.put("since", crate::clock::now()); t.put("retried", 0);
        crate::finish::rounds::reset(t); // your retry: `review.total` counts afresh
        Ok(Change::Write)
    })?;
    spawn_runner("pipeline", id, &[]);
    Ok(Some(say(t, format!("{id}: its reviewer is gone, reviewing again"))))
}
