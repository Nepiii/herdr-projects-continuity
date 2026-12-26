//! What a session whose `approve` or `approve --anyway` is refused is told, and what a task's agent is told of another
//! task's approval (docs/who-speaks.md): under `approve.coordinator yes` the way of the coordinator of the task's repo, for
//! the session to run itself; without it, or for a yes the board keeps for Jean, Jean's own way. Words only: who may say
//! yes is coordinator_yes.rs's.
use super::coordinator_yes::{allowed, way};
use crate::coordinator::jeans_own;
use crate::flow::send::shim;
use crate::json::*;
use crate::store::tasks::{find, Task};

/// A yes the board keeps for Jean, also under `approve.coordinator yes`: a point for Jean, a stop at its tokens, a plan, a
/// pick, an agent's permission prompt, a change of the repo's own settings file.
fn kept_for_jean(t: &Task) -> bool {
    jeans_own::why(t).is_some_and(|w| w != "autopilot") || (t.s("stage") == "asks" && t.s("kind") == "permission") || crate::autopilot::care::repo_file_held(t)
}
/// The coordinator's way; None: Jean's.
fn by_coordinator(t: &Task, what: &str) -> Option<String> {
    if !allowed() || kept_for_jean(t) { return None; }
    let id = t.s("id");
    Some(format!("{id} was not merged: {what} is not a session's to give. The repo's coordinator can give it: tell it yourself, and ask Jean for no click and no command. If Jean gave you a yes, pass on Jean's exact words: the coordinator checks and decides by its own rules. {}", way(t, &format!("what waits for {id}, why, and Jean's exact words if there are any"))))
}
/// Why a session's `approve` of a risky task is refused.
pub fn risky(t: &Task) -> String {
    by_coordinator(t, "it is risky, and the yes to a risky task").unwrap_or_else(|| format!("{0} was not merged: it is risky, and a risky task waits for Jean's approval, from Jean's own terminal or the board: herdr-projects approve {0}", t.s("id")))
}
/// Why a session's `approve --anyway` of the task it names `id` is refused.
pub fn anyway(id: &str) -> String {
    find(id).ok().and_then(|t| by_coordinator(&t, "approve --anyway, over a failed review or GitHub's failed checks,"))
        .unwrap_or_else(|| format!("{id} was not merged: approve --anyway, over a failed review or GitHub's failed checks, is Jean's own, from Jean's own terminal or the board."))
}
/// The rule of a task's agent whose work waits for another task's approval; empty without the setting. The agent of a task
/// autopilot added may only report (autopilot/allow.rs): the board tells its coordinator of that wait.
pub fn agent_rule(t: &Obj) -> String {
    if !allowed() { return String::new(); }
    let (cmd, id) = (shim().display().to_string(), t.s("id"));
    let never = "When your work waits for the approval of another task, never ask the human for it, nor for a click or a command: under approve.coordinator yes the coordinator of that task's repo decides.";
    if t.at("autopilot").is_object() { return format!("{never} Stop with --kind other as said above, and name that task in the message: your coordinator is told."); }
    format!("{never} Tell it yourself, as part of your own task: {cmd} coordinator --project <that task's repo> tell \"<the task, why your work waits for it, and the human's exact words if they gave any>\". Then, if nothing is left to do but wait, stop with --kind other as said above. To go on by yourself once that task is done, ask in the same message that yours be put after it once you have stopped: {cmd} delegate {id} --after <that task>.")
}
