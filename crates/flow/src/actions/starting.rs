//! A message to a task whose agent is not up yet: queued, starting, setting up, or its agent being started again. It is
//! kept in the task's inbox: the start under way hands it over with what it types first (delegate/launch.rs), so it cuts
//! no start off and starts nothing more. To the task it is a message like any other: a yes given before it is taken back.
use super::shared::{say, Said};
use super::talk::{rearm, take_back_yes};
use crate::err::Res;
use crate::json::*;
use crate::runner::runner_alive;
use crate::store::inbox::queue_text;
use crate::store::tasks::{change_with, Change, Task};

/// The stages before its agent's program is up.
const STAGES: [&str; 3] = ["queued", "starting", "setup"];
/// Its agent is on its way. Started again, the task is at work already: until its runner has the program up.
pub fn on_its_way(t: &Task) -> bool {
    STAGES.contains(&t.s("stage")) || (t.s("stage") == "working" && t.at("runner").s("job") == "restart" && runner_alive(t) && t.i("startedAgentAt") < t.at("runner").i("started"))
}
/// Keep the words for the start under way. None: its agent came up meanwhile, and nothing was kept.
pub fn keep(t: &Task, words: &str, keep_intent: bool, chat: bool) -> Res<Option<Said>> {
    let id = t.s("id");
    crate::limits::budget::held(t)?;
    crate::flow::git::cancel_auto_merge(t)?; // a failure keeps nothing
    let kept = std::cell::Cell::new(false);
    // Looked at again under the task's lock, which the start takes to say that the program is up and to take the words.
    let t = change_with(id, 10000, false, |t| {
        if !on_its_way(t) { return Ok(Change::Keep); }
        if t.s("stage") == "working" { // started again: all a message does, but for the time its turn began, which would stop that start
            let armed = t.at("armedAt").clone();
            rearm(t, keep_intent, false, chat)?;
            t.put("armedAt", armed);
        } else if !keep_intent { take_back_yes(t); } // its delegation did the rest
        kept.set(true);
        Ok(Change::Write)
    }, || queue_text(id, words, Obj::new()))?;
    Ok(kept.get().then(|| say(t, format!("{id}: its agent is not up yet. Your message is kept, and goes to it once it is."))))
}
