//! A chat-only task at the end of its agent's turn, and at its end (chat_only.rs in sw-core). A finished
//! answer rests, a question waits for the human (chat_rest.rs in sw-core), and nothing else follows: no check, no review, no push, no pull request, no merge. It ends only when the human says so (yes on the
//! board, `finish`): done, with the agent's last message (or its report) as its summary. A change its agent made in the
//! repo anyway is never merged, and the line says so. A finished task reopened as a chat is put back as it stood, and
//! one archived before it was through goes back to where it stood, in the archive.
use super::pipeline_end::done;
use super::research::kept_report;
use super::shared::first_line;
use crate::chat_only::is_chat;
use crate::err::Res;
use crate::flow;
use crate::json::*;
use crate::research::{changed_words, changes_of, keep_report};
use crate::runner::Guard;
use crate::store::repos::{cwd_of, is_repo};
use crate::store::tasks::one_line;
use std::path::Path;

/// The turn ended: a chat-only task rests, or waits for the answer to the question it ended on, its agent's last words
/// on its row. False for any other task.
pub fn turn_over(g: &mut Guard, said: &str) -> Res<bool> {
    let t = g.check()?;
    if !is_chat(&t) { return Ok(false); }
    let report = keep_report(&t, || crate::review_page::artifact_base(t.s("id")));
    let last = said.lines().map(str::trim).filter(|l| !l.is_empty()).last().unwrap_or("").to_string();
    let w = g.set(|t| {
        crate::chat_rest::turn_over(t, said); t.put("msg", if last.is_empty() { "Your turn".to_string() } else { one_line(&last, 2048) });
        t.put("mergeIntent", Value::Null); t.put("failure", Value::Null);
        if let Some(r) = &report { t.put("report", r.clone()); }
    })?;
    flow::sidebar::tell_sidebar(&w);
    Ok(true)
}
/// The human said it is done: the task is done, with nothing checked, reviewed, pushed or merged.
pub fn end(g: &mut Guard, said: &str) -> Res<()> {
    g.set(|t| { t.put("mergeIntent", Value::Null); t.put("summary", said.trim()); })?;
    let t = kept_report(g)?;
    let cwd = cwd_of(&t);
    let dir = if t.b("worktree") && Path::new(t.s("worktree")).exists() { t.t("worktree") } else if is_repo(&cwd) { cwd.display().to_string() } else { String::new() };
    // A reopened task's changes are the chat's own: since the commit its folder was on when it was reopened.
    // Counted from its mark where it has one (what was unsaved then is not the chat's), else from that commit.
    let since = if t.at("reopened").is_object() { let mut c = t.clone(); c.put("baseSha", t.at("reopened").t("head")); c.put("startMark", t.at("reopened").at("mark").clone()); c.del("syncedTo"); c.del("branch"); if c.at("startMark").is_object() { c.del("worktree"); } c } else { t.clone() };
    let list = if dir.is_empty() { vec![] } else { changes_of(&since, Path::new(&dir)).unwrap_or_default() };
    let first = first_line(said);
    let changed = if list.is_empty() { String::new() } else { format!("Chat only, but its agent changed the repo ({}): nothing was pushed, opened or merged.", changed_words(&list)) };
    let with = |msg: String| if changed.is_empty() { msg } else { format!("{msg}{} {changed}", if msg.ends_with('.') { "" } else { "." }) };
    // A finished task reopened in its conversation (delegate/reopen_done.rs): done again as it stood, its own line,
    // summary and the rest put back first; back in the archive, if it was there, once its clean-up has run.
    if t.at("reopened").is_object() {
        let from = t.at("reopened").at("from").as_object().cloned().unwrap_or_default();
        // No stage kept: reopened by the first version of `reopen`, which reopened only done tasks and kept less.
        let through = from.get("stage").map_or(true, |v| v.as_str() == Some("done"));
        let kept: &[&str] = if from.contains_key("stage") { &crate::delegate::reopen_done::KEPT } else { &crate::delegate::reopen_done::KEPT_FIRST };
        let t = g.set(|t| {
            for k in kept.iter().filter(|k| **k != "archivedAt" && !(through && crate::delegate::reopen_done::GOES_ON.contains(k))) { match from.get(*k) { Some(v) => t.put(k, v.clone()), None => t.del(k) } }
            t.del("reopened");
            // Its review as it was, unless the chat changed the code it was of.
            if !list.is_empty() && t.at("review").is_object() { t.obj_mut("review").put("stale", true); }
        })?;
        // Archived before it was through: as it stood, with its work, back in the archive with its space closed.
        if !through {
            let w = g.set(|t| { t.put("msg", one_line(&with(t.t("msg")), 2048)); t.put("archivedAt", from.get("archivedAt").cloned().unwrap_or(Value::Null)); })?;
            crate::actions::archive::close_space(&w);
            let _ = crate::leftovers::sweep::free_ended(&w); // its agent gone with its space, as archiving does
            flow::sidebar::tell_sidebar(&w);
            return Ok(());
        }
        done(g, &t, &with(t.t("msg")), None)?;
        if let Some(at) = from.get("archivedAt").filter(|v| !v.is_null()) { let w = g.set(|t| t.put("archivedAt", at.clone()))?; flow::sidebar::tell_sidebar(&w); }
        return Ok(());
    }
    let msg = if t.at("report").b("link") { format!("Chat ended. Report: {}", t.at("report").s("link")) } else if first.is_empty() { "Chat ended".into() } else { first };
    done(g, &t, &with(msg), None)
}
