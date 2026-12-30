//! A new conversation for a task whose own will not start again: `retry --fresh`, `delegate --fresh`, or the board by
//! itself once two resumes in a row on the same conversation ended before they took their text (`claude --resume` ending at once). Same
//! worktree, branch and settings; its first message is the task, where its work stands, and what waits for it.
//! docs/fresh-conversation.md.
use crate::clock::now;
use crate::json::*;
use crate::runner::spawn_runner;
use crate::store::repos::{cwd_of, git_out};
use crate::store::reviews::review_history;
use crate::store::tasks::{one_line, update_wait, Change, Task};

/// The row of a task whose agent is being started in a new conversation.
pub const STARTING: &str = "Starting the agent again in a new conversation";
/// The row of a task whose conversation is resumed once more, by the board, after a resume that ended at once.
pub const RESUMING: &str = "Starting the agent again: its program ended before it took its text";
/// How many resumes in a row on one conversation may end before they took their text.
pub const ENDED_MAX: i64 = 2;

/// The task forgets its conversation and starts the next one anew (`freshPending`, taken by the next start). What it
/// was and why stays in `freshStart`, shown in its details; a failure worth knowing goes in the first message.
pub fn mark(t: &mut Task, why: &str, auto: bool) {
    let f = t.at("failure");
    let failure = if f.is_object() && f.s("stage") != "send" { json!({ "title": f.at("title"), "detail": f.at("detail") }) } else { Value::Null };
    t.put("freshStart", json!({ "at": now(), "why": why, "auto": auto, "session": t.at("session"), "failure": failure }));
    t.put("freshPending", true);
    crate::finish::work_note::spend(t, crate::finish::work_note::RUN);
    t.put("session", Value::Null); t.put("transcript", Value::Null);
    t.del("resumedFrom"); t.del("resumeEnded");
    let h = t.obj_mut("handled"); h.put("msg", Value::Null); h.put("pos", 0);
}

/// Mark it, at work again, for the restart job: retry's and the board's own.
/// An approval to merge given for the old work is taken back: the new work asks again, as a new delegation does.
pub fn begin(t: &mut Task, why: &str, auto: bool) {
    mark(t, why, auto);
    if t.b("mergeIntent") || t.s("stage") == "approval" { t.put("requireApproval", true); }
    t.put("mergeIntent", Value::Null);
    crate::flow::ready::cancel(t);
    t.put("stage", "working"); t.put("msg", STARTING); t.put("since", now()); t.put("armedAt", now());
    t.put("failure", Value::Null); t.put("expectedWake", Value::Null);
}

/// The first message of the new conversation: the task as at its first start, where the work stands, and what waits.
pub fn prompt(t: &Task, waiting: &[String]) -> String {
    let todo = if waiting.iter().all(|w| w.trim().is_empty()) { "Nothing else waits for you: continue the task from the state of this branch.".to_string() }
        else { format!("What waits for you (sent to your earlier conversation, never read by it):\n\n{}", waiting.iter().filter(|w| !w.trim().is_empty()).cloned().collect::<Vec<_>>().join("\n\n")) };
    [super::rules::first_prompt(t), format!("Your earlier conversation on this task could not be resumed: this is a new one, in the same worktree, on the same branch. Where the work stands:\n\n{}", state(t)), todo]
        .into_iter().filter(|s| !s.is_empty()).collect::<Vec<_>>().join("\n\n")
}

/// What waits for the new conversation: the text the old one never took, then what waited in the inbox. Of a first
/// message never taken, only what went with it: what a new conversation's own first message handed on (`freshWaited`),
/// or the messages after a first start's prompt. The task's part is in the new first message anyway.
pub fn pending(t: &Task, waiting: &[String]) -> Vec<String> {
    let u = t.at("unsent");
    let mut all: Vec<String> = if !u.is_object() { vec![] } else if !u.b("first") { vec![u.t("text")] }
        else if t.at("freshWaited").is_array() { t.arr("freshWaited").iter().map(|v| v.as_str().unwrap_or("").to_string()).filter(|s| !s.is_empty()).collect() }
        else { u.s("text").strip_prefix(super::rules::first_prompt(t).as_str()).map(|r| r.trim().to_string()).filter(|r| !r.is_empty()).into_iter().collect() };
    all.extend(waiting.iter().cloned());
    all
}

/// The first message of a new conversation, what it hands on noted (`freshWaited`) for a next one if it is never taken.
pub fn first_message(g: &mut crate::runner::Guard, t: &Task, waiting: &[String]) -> crate::err::Res<String> {
    let all = pending(t, waiting);
    let p = prompt(t, &all);
    g.set(|t| { t.put("freshWaited", json!(all)); })?;
    Ok(p)
}

/// Where the work stands: the branch's commits, what is not committed, its pull request, its last review or failure,
/// and the agent's last message.
pub fn state(t: &Task) -> String {
    let dir = cwd_of(t);
    let base = if t.b("baseSha") { t.t("baseSha") } else if t.b("from") { t.t("from") } else { String::new() };
    let range = if base.is_empty() { "HEAD".to_string() } else { format!("{base}..HEAD") };
    let log = git_out(&dir, &["log", "--oneline", "-n", "30", &range]).map(|s| s.trim().to_string()).unwrap_or_default();
    let status = git_out(&dir, &["status", "--short"]).map(|s| s.lines().take(30).collect::<Vec<_>>().join("\n")).unwrap_or_default();
    let branch = if t.b("branch") { t.t("branch") } else { "this folder".into() };
    let mut out = vec![if log.is_empty() { format!("Commits on {branch}: none yet.") } else { format!("Commits on {branch}:\n{log}") }];
    if !status.trim().is_empty() { out.push(format!("Not committed:\n{status}")); }
    out.push(if t.b("pr") { format!("Pull request: {}", t.s("pr")) } else { "Pull request: none yet.".into() });
    if let Some(rv) = review_history(t).last() {
        let text = if rv.b("error") { rv.t("error") } else { rv.t("text") };
        out.push(format!("Last review (round {}): {}", rv.i("round"), one_line(&text, 1500)));
    }
    let f = t.at("freshStart").at("failure");
    if f.is_object() { out.push(format!("Last failure: {}\n{}", f.s("title"), one_line(f.s("detail"), 1500))); }
    if t.b("said") { out.push(format!("Your last message was:\n{}", one_line(t.s("said"), 1500))); }
    out.join("\n\n")
}

/// The first resume that ended so: the next one at once, with the same text. Waiting for someone, or for the silence
/// reminder 15 minutes later, held the text back all that time (seen on 23/12/2026).
fn again(t: &mut Task) {
    crate::flow::ready::cancel(t);
    t.put("stage", "working"); t.put("msg", RESUMING); t.put("since", now()); t.put("armedAt", now()); t.put("failure", Value::Null);
}

/// A program that ended before it took the text typed into it (submit.rs). When it was a resume, counted on its
/// conversation and resumed once more at once; the second in a row, the task starts again by itself in a new one, and says so in its details.
pub fn after_ended(id: &str, m: &Value) {
    let mut go = false;
    let _ = update_wait(id, 10000, |t| {
        go = false;
        if !crate::submit::not_started(t) { return Ok(Change::Keep); }
        let resume = !m.b("first") && t.b("session") && t.s("resumedFrom") == t.s("session");
        if !resume { if !t.has("resumeEnded") { return Ok(Change::Keep); } t.del("resumeEnded"); return Ok(Change::Write); }
        let had = if t.at("resumeEnded").s("session") == t.s("session") { t.at("resumeEnded").i("n") } else { 0 };
        if had + 1 < ENDED_MAX { let s = t.t("session"); t.put("resumeEnded", json!({ "session": s, "n": had + 1 })); again(t); go = true; return Ok(Change::Write); }
        let why = format!("its conversation {} ended {ENDED_MAX} times in a row before it took its text", t.s("session"));
        begin(t, &why, true);
        go = true;
        Ok(Change::Write)
    });
    if go { spawn_runner("restart", id, &[]); }
}
