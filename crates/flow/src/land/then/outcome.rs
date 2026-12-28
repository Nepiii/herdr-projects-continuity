//! What a run of the after-merge step makes of its task, from the step's table of exit codes: done (its clean-up goes
//! on, the tasks queued after it start, and the repo's other steps that failed or wait run again); `agent`: failed, and
//! its output goes back to the task's agent, as a red check's does, in a new round, with nobody told; `notify`: failed,
//! and `board.notify` is told with the proof; `wait`: it waits for your OK under the motif `irreversible`, set by the
//! board, and you are told the last line the command printed. Written only while the task stands where the run found
//! it. A run by itself (after another task's step) changes nothing but to done, and tells nobody.
use super::run::{Mode, Ran};
use crate::clock::now;
use crate::json::*;
use crate::store::failures::failure_patch;
use crate::store::keys::{repo_keys, say_id};
use crate::store::settings::lookup::setting_text;
use crate::store::tasks::{update_wait, Change, Task};

/// How it is run again, as the task's line and its notification say it.
pub fn again_words(id: &str) -> String { format!("herdr-projects merge-then {id}") }
/// Writes the outcome, if the task still stands in `found` (its stage when the run began). The task, when a run of
/// its own (not one by itself) gave done: the repo's other steps that failed or wait then run again (again.rs), once
/// the caller let go of the repo's turn.
pub fn apply(id: &str, r: &Ran, mode: Mode, found: &str) -> Option<Task> {
    let spent = crate::store::tasks::get(id).is_some_and(|t| t.at("mergeThen").i("sent") as f64 >= number(&crate::store::settings::lookup::setting("review.rounds", Some(&t))));
    // Sent back as many times as `review.rounds` lets a red check go back: then it is yours, as a red check's is.
    let o = if r.outcome == "agent" && spent { "notify" } else { r.outcome.as_str() };
    if mode == Mode::Auto && o != "done" { note(id, r, found); return None; }
    let mut wrote = false;
    let t = update_wait(id, 10000, |t| {
        if t.s("stage") != found || t.b("archivedAt") { return Ok(Change::Keep); }
        wrote = true;
        mark(t, r);
        for k in ["kind", "suggest"] { t.del(k); }
        if t.at("blocked").s("by") == "board" { t.put("blocked", Value::Null); }
        let head = format!("Merged · after-merge step {}", match o { "done" => "done".to_string(), "wait" => "waits for your OK".into(), _ => format!("failed{}", r.code.map(|c| format!(" (code {c})")).unwrap_or_default()) });
        match o {
            "done" => { t.put("stage", "done"); t.put("failure", Value::Null); let m = format!("{head}{}", crate::land::main_check::skipped(t)); t.put("msg", m); }
            "wait" => {
                t.put("stage", "asks"); t.put("kind", "permission");
                let m = crate::store::tasks::one_line(&format!("{head}: {}", if r.line.is_empty() { again_words(t.s("id")) } else { r.line.clone() }), 2048);
                t.put("msg", m.clone()); t.put("failure", Value::Null);
                t.put("blocked", json!({ "at": now(), "motif": "irreversible", "by": "board", "msg": m }));
                t.put("notice", json!({ "event": "needs you", "stage": "asks", "at": now() }));
            }
            _ => {
                let agent = o == "agent";
                t.put("stage", "failed"); t.put("msg", head);
                let next = if agent { format!("The output went back to the agent. Once the cause is fixed: {}", again_words(t.s("id"))) } else { format!("Look at the proof ({}), then run it again: {}", r.proof, again_words(t.s("id"))) };
                for (k, v) in failure_patch(&obj(json!({ "stage": "aftermerge", "title": "After-merge step failed", "detail": detail(r), "next": next, "agentCanFix": agent, "auth": false }))) { t.insert(k, v); }
                // Told here with its proof (notify), or not at all (agent): the board's own pass does not tell it again.
                t.put("notice", json!({ "event": "failed", "stage": "failed", "at": now() }));
            }
        }
        Ok(Change::Write)
    });
    let Ok(t) = t else { return None };
    if !wrote { return None; }
    crate::flow::sidebar::tell_sidebar(&t);
    match o {
        "done" => { crate::land::tidy(id, "always"); if r.ran && mode != Mode::Auto { return Some(t); } }
        "agent" => send_back(&t, r),
        _ if r.outcome == "agent" => tell(&t, &Ran { line: format!("{} (renvoyée à l'agent autant de fois que review.rounds le permet)", r.line), ..r.clone() }),
        _ => tell(&t, r),
    }
    None
}
/// A run that changed nothing of the task: its proof and outcome are kept all the same.
fn note(id: &str, r: &Ran, found: &str) {
    let _ = update_wait(id, 10000, |t| { if t.s("stage") != found { return Ok(Change::Keep); } let state = t.at("mergeThen").t("state"); mark(t, r); t.obj_mut("mergeThen").put("state", state); Ok(Change::Write) });
}
fn mark(t: &mut Task, r: &Ran) {
    let state = match r.outcome.as_str() { "done" => "done", "wait" => "wait", _ => "failed" };
    let m = t.obj_mut("mergeThen");
    m.put("state", state); m.put("outcome", r.outcome.as_str()); m.put("code", r.code.map(Value::from).unwrap_or(Value::Null)); m.put("line", r.line.as_str()); m.put("at", now());
    if r.ran { let n = m.i("runs") + 1; m.put("runs", n); m.put("proof", r.proof.as_str()); }
}
fn detail(r: &Ran) -> String {
    let mut d = String::new();
    if !r.command.is_empty() { d.push_str(&format!("Command: {}\nExit code: {}\n", r.command, r.code.map(|c| c.to_string()).unwrap_or_else(|| "none (stopped)".into()))); }
    if !r.proof.is_empty() { d.push_str(&format!("Proof: {}\n", r.proof)); }
    format!("{d}\n{}", r.output)
}
/// The output goes back to the task's agent, as a red check's does: its work merged and was cleaned up, so a new round
/// starts with it, in a fresh worktree. Its next merge runs the step again.
fn send_back(t: &Task, r: &Ran) {
    let id = t.t("id");
    let text = format!("The after-merge step failed on the commit your work merged in ({}), so this task is not done.\n\n{}\n\nFix the cause in a new change on top of main, run the checks and finish again: its merge runs the step again. If the cause is not yours to fix, report blocked and say why.", t.at("mergeThen").s("commit"), crate::store::failures::bound_detail(&detail(r)));
    // Its last round's space goes first, as a merge's clean-up would have taken it: the new round is a fresh one.
    if !crate::flow::git::cleaned_up(t) { if let Some(now) = crate::store::tasks::get(&id) { crate::land::cleanup(&now, "always"); } }
    let _board = crate::who_speaks::from_afar("board"); // the board's own new round: no count starts again
    let _ = update_wait(&id, 10000, |t| { let n = t.at("mergeThen").i("sent") + 1; t.obj_mut("mergeThen").put("sent", n); Ok(Change::Write) });
    let retried = t.i("retried"); // a new round of the board's own keeps the count of its lost steps
    let sent = crate::store::inbox::queue_text(&id, &text, Obj::new()).and_then(|_| crate::actions::start::delegate_with(&id, vec![], Default::default()).map(|_| ()));
    if sent.is_ok() { let _ = update_wait(&id, 10000, |t| { t.put("retried", retried); Ok(Change::Write) }); }
    if let Err(e) = sent {
        let _ = update_wait(&id, 10000, |t| { if t.s("stage") != "failed" { return Ok(Change::Keep); } let m = format!("{} · not sent to the agent: {}", t.s("msg"), crate::finish::shared::first_line(&e.msg)); t.put("msg", m); Ok(Change::Write) });
    }
}
/// `board.notify` is told, with the proof and how to run it again (`wait`: the last line the command printed).
fn tell(t: &Task, r: &Ran) {
    let how = setting_text("board.notify", None);
    if how == "none" || how == "bell" { return; }
    let id = t.t("id");
    let event = if r.outcome == "wait" { "needs you" } else { "failed" };
    let what = if r.outcome == "wait" { "attend ton accord" } else { "en échec" };
    let title = format!("{} {} : étape après fusion {what}{} : {} ; preuve {} ; relance : {}", say_id(&id, &repo_keys()), t.s("title"), r.code.map(|c| format!(" (code {c})")).unwrap_or_default(), r.line, if r.proof.is_empty() { "aucune" } else { &r.proof }, again_words(&id));
    crate::runner::detached_sh(&how, &[("HERDR_PROJECTS_ID", id), ("HERDR_PROJECTS_TITLE", title), ("HERDR_PROJECTS_EVENT", event.into())]);
}
