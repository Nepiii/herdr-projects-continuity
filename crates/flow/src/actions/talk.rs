//! Talking to a task's agent: a reply, what every human-started turn does to a task, stop.
use super::plan::{awaits_plan, plan_reply, sent_back};
use super::shared::{is_agent_stage, say, Said};
use super::start::{delegate, delegate_with};
use super::starting;
use super::stop_ends::{end_launched, Ended};
use crate::agents::installed::interrupt_key;
use crate::attempts::words::standing_of;
use crate::clock::now;
use crate::err::{Error, Res};
use crate::finish::review_limit::{in_your_place, refuse_session, stopped as stopped_at_review};
use crate::finish::session_restart;
use crate::flow;
use crate::json::*;
use crate::limits::run::granted;
use crate::runner::{runner_alive, spawn_runner};
use crate::store::attempts::attempts_of;
use crate::store::handovers::fresh_list;
use crate::store::inbox::queue_text;
use crate::store::tasks::{assert_unarchived, change_as, change_with, find, get, update, Change, Task};
use crate::who_speaks::{start_counts, you};

const JEAN: &str = "Message de Jean :\n";

/// Quote each line so the message has a clear boundary even when it contains headings or blank lines.
pub fn jean_message(text: &str) -> String {
    let quoted = text.split('\n').map(|line| format!("> {line}")).collect::<Vec<_>>().join("\n");
    format!("{JEAN}{quoted}")
}

/// Show the original words in the chat, which already labels them by sender.
pub fn jean_words(text: &str) -> Option<String> {
    let quoted = text.strip_prefix(JEAN)?;
    let lines: Option<Vec<_>> = quoted.lines().map(|line| line.strip_prefix("> ")).collect();
    lines.map(|lines| lines.join("\n"))
}

/// Words typed for a task's agent (`by`: who_speaks.rs): noted as theirs, so its conversation says
/// who said them, then told.
pub fn reply(id: &str, text: &str, by: &str) -> Res<Said> {
    let _open = session_restart::open(); // an ordinary session's `tell` may start it again
    if let Ok(t) = find(id) {
        if let Some(question) = super::blocked::active(&t) {
            return super::decision::send(t.s("id"), text.trim(), by, question);
        }
        refuse_session(&t)?;
        crate::limits::budget::held(&t)?;
        crate::store::said_by::note_person(t.s("id"), by, text.trim());
    }
    let _actor = crate::who_speaks::resolution(by);
    tell_as(id, text, false, true)
}

/// A button answers the question displayed when it was pressed, even if a new report arrives before the job runs.
pub fn decision_reply(id: &str, text: &str, by: &str, question: &Value) -> Res<Said> {
    let text = text.trim();
    if text.is_empty() { crate::fail!("Écrivez votre réponse."); }
    super::decision::send(id, &jean_message(text), by, question)
}
/// A command can have arguments, but a multiline reply is always a message.
fn command_word(text: &str) -> Option<&str> {
    if !text.starts_with(['/', '$']) || text.contains(['\n', '\r']) { return None; }
    text.split_ascii_whitespace().next()
}

/// The built-in commands recognized by the board also work for an agent on another machine.
pub fn board_prompt(text: &str, fresh: bool) -> String {
    if !fresh && matches!(command_word(text), Some("/clear" | "/new" | "/compact" | "/model")) {
        return text.into();
    }
    jean_message(text)
}

pub fn reply_from_board(id: &str, text: &str, fresh: bool) -> Res<Said> {
    let text = text.trim();
    if text.is_empty() { crate::fail!("Nothing to send."); }
    // A local agent's installed skills use the same exact triggers as the board's picker.
    let skill = !fresh && command_word(text).is_some_and(|word| find(id).is_ok_and(|t| {
        crate::agents::skills::offered(t.s("agent"), &crate::store::repos::cwd_of(&t))
            .iter().any(|s| s.typed == word)
    }));
    let prompt = if skill { text.to_string() } else { board_prompt(text, fresh) };
    reply(id, &prompt, crate::status_words::who::YOU)
}
/// A reply from the board is a human turn: it re-arms the pipeline, revokes an approval, cancels a pending
/// auto-merge and marks the old review stale, exactly as typing in the agent's own terminal does.
pub fn tell(id: &str, text: &str, keep_intent: bool) -> Res<Said> { tell_as(id, text, keep_intent, false) }
/// `chat`: these are a person's own words (`reply`), so a chat with reviewed work re-reviews only what it changes
/// (flow/chat.rs). The board's own messages on your key (send the review back, retry, carry on) are no chat.
pub fn tell_as(id: &str, text: &str, keep_intent: bool, chat: bool) -> Res<Said> {
    let cur = find(id)?;
    assert_unarchived(&cur)?;
    refuse_session(&cur)?;
    let (cid, for_you) = (cur.t("id"), in_your_place(&cur).is_some()); // told (coordinator_yes.rs)
    let typed = text.trim();
    if typed.is_empty() { crate::fail!("Nothing to send."); }
    // A reply to a plan that waits for you sends the plan back to its writer with these words.
    let back = awaits_plan(&cur);
    let words = if back { plan_reply(&cur, typed) } else { typed.to_string() };
    if back { crate::store::said_by::carry(&cid, typed, &cid, &words); } // your words, inside the board's: still yours
    // A reply to a task that never had an agent starts one with that message, through the normal delegation path.
    if !flow::task::is_agent_task(&cur) && ["todo", "progress"].contains(&cur.s("stage")) {
        queue_text(&cid, &words, Obj::new())?;
        let t = if chat { delegate_with(&cid, vec![], Default::default())? } else { delegate(&cid, vec![])? };
        return Ok(say(t, format!("{cid}: an agent is starting on it with your message")));
    }
    // Its attempts are under way: your words go to every one that is still in it.
    if cur.s("stage") == "attempts" {
        let n = now();
        let mut live: Vec<Task> = attempts_of(&cur).into_iter().filter(|c| ["works", "needs"].contains(&standing_of(c, n)) && flow::task::is_agent_task(c)).collect();
        if live.is_empty() { crate::fail!("{cid}: none of its attempts can take a message right now."); }
        let asking: Vec<Task> = live.iter().filter(|c| standing_of(c, n) == "needs").cloned().collect(); // an answer is for the ones that asked
        if !asking.is_empty() { live = asking; }
        for c in &live { crate::store::said_by::carry(&cid, &words, c.s("id"), &words); tell(c.s("id"), &words, keep_intent)?; }
        let msg = if live.len() == 1 { format!("Sent to attempt {}", live[0].s("letter")) } else { format!("Sent to {} attempts ({})", live.len(), live.iter().map(|c| c.t("letter")).collect::<Vec<_>>().join(", ")) };
        return Ok(say(get(&cid).unwrap_or(cur), msg));
    }
    if cur.s("stage") == "pick" { crate::fail!("{cid} waits for you to pick one of its attempts. Pick first: your words then go to that one's agent."); }
    cleaning_up(&cur)?;
    // Its agent is not up yet: the start under way takes the words. Up by the time they are kept: told as any other.
    if starting::on_its_way(&cur) { return match starting::keep(&cur, &words, keep_intent, chat)? { Some(said) => Ok(said), None => tell_as(id, text, keep_intent, chat) }; }
    // The board's own words never start a done task again: refused before they are queued for its agent.
    if cur.s("stage") == "done" && !chat { return update(&cid, |t| { if t.s("stage") != "done" { crate::fail!("{cid} was started again meanwhile: nothing was sent."); } t.put("stage", "working"); Ok(Change::Write) }).map(|t| say(t, String::new())); }
    // A reply to work that ended and was cleaned up starts a new round with that message, in a fresh worktree.
    if cur.s("stage") == "done" && flow::git::cleaned_up(&cur) {
        queue_text(&cid, &words, Obj::new())?;
        return Ok(say(delegate_with(&cid, vec![], Default::default())?, format!("{cid}: an agent is starting a new round with your message")));
    }
    flow::live::assert_live(&cur)?;
    if cur.s("stage") == "merging" && runner_alive(&cur) && !cur.b("autoMerge") { crate::fail!("Wait for the merge to finish before replying."); }
    flow::git::cancel_auto_merge(&cur)?; // a failure sends nothing and keeps the draft
    let live = flow::live::live_of(&cur, &flow::live::read_session(cur.at("link").s("socket")), &crate::herdr::cli::current_socket());
    if live.b("gone") || live.at("status").is_null() { // the agent has exited: start it again, with the words waiting for it
        change_with(&cid, 2000, chat, |t| { rearm_from(&cur, t, keep_intent, false, chat)?; if back { sent_back(t); } Ok(Change::Write) }, || queue_text(&cid, &words, Obj::new()))?;
        spawn_runner("restart", &cid, &[]);
        if for_you { if let Some(t) = get(&cid) { crate::finish::coordinator_yes::tell(&t); } }
        let said = if cur.b("asleep") { "Its agent was asleep: waking it with your message, in the same conversation." } else { "The agent had exited: starting it again with your message." };
        return Ok(say(get(&cid).unwrap_or(cur), said));
    }
    let t = change_as(&cid, chat, |t| { rearm_from(&cur, t, keep_intent, true, chat)?; if back { sent_back(t); } Ok(Change::Write) })?;
    flow::sidebar::tell_sidebar(&t);
    if for_you { crate::finish::coordinator_yes::tell(&t); }
    if cur.s("stage") == "asks" { flow::dialog::close(&cur); } // the window it asks in takes no text: closed, unless a login
    let how = flow::send::deliver(&t, &words, None, false)?;
    let goes_on = flow::chat::during(&t) && ["reviewing", "reviewneeds"].contains(&t.s("stage"));
    let msg = if how == "queued" { "queued: open the agent and answer its dialog first" } else if back { "The plan went back to its writer with your words" } else if goes_on { "Sent to the agent: the review goes on unless the code changes" } else { "Sent to the agent" };
    Ok(say(get(&cid).unwrap_or(t), msg))
}
/// A task that just ended is being cleaned up: a reply waits for that, or its work would go with the worktree.
fn cleaning_up(t: &Task) -> Res<()> {
    if t.s("stage") == "done" && runner_alive(t) { return Err(Error::busy(format!("{} is cleaning up after it finished. Try again in a moment.", t.s("id")))); }
    Ok(())
}
/// The same for a message, of a task that was read as `cur` before its lock was taken: one stopped at the review limit
/// is started again once, by the human (or who may in their place: its counts start again too, and it is kept).
pub fn rearm_from(cur: &Task, t: &mut Task, keep_intent: bool, live: bool, chat: bool) -> Res<()> {
    refuse_session(t)?;
    if starting::on_its_way(t) { return Err(Error::busy(format!("{}: its agent has just been asked to start, and nothing was sent. Try again in a moment.", t.s("id")))); }
    if stopped_at_review(cur) && !stopped_at_review(t) { crate::fail!("{} was started again meanwhile: nothing was sent.", t.s("id")); }
    let (at_limit, for_you) = (stopped_at_review(t), in_your_place(t));
    rearm(t, keep_intent, live, chat)?;
    if at_limit { t.del(session_restart::KEY); }
    if let Some(who) = for_you {
        if who.b("session") { t.put(session_restart::KEY, now()); }
        start_counts(t);
        crate::finish::coordinator_yes::note_restart(t, who);
    }
    Ok(())
}
/// A yes given before new words covers nothing they ask for: the merge it was for is called off, and asks again.
pub fn take_back_yes(t: &mut Task) {
    if t.b("mergeIntent") || t.s("stage") == "approval" { t.put("requireApproval", true); }
    t.put("mergeIntent", Value::Null);
}
/// What every turn started by a message or a key does to a task; its counts start again for you alone (who_speaks.rs).
/// `chat` (your own words) with `live` (the agent is there to answer): a review under way goes on while you chat with it
/// (flow/chat.rs), the stage stays and the turn is the chat's.
pub fn rearm(t: &mut Task, keep_intent: bool, live: bool, chat: bool) -> Res<()> {
    cleaning_up(t)?;
    crate::limits::budget::held(t)?;
    let you = you();
    if !chat { t.del("chat"); }
    else if flow::chat::begin(t, "board", live && runner_alive(t)) == flow::chat::Began::During { granted(t, you); if you { start_counts(t); } return Ok(()); }
    crate::finish::work_note::asked(t); // its stop may not have been seen yet
    granted(t, you); // stopped at a limit: your word gives it the limit once more
    t.del("etaWake");
    if chat && let Some(q) = super::blocked::active(t) {
        let mut question = q.as_object().cloned().unwrap_or_default();
        question.put("suggest", t.at("suggest").s("text"));
        question.put("answeredAt", now());
        t.put("answeredQuestion", question);
    } else { t.del("answeredQuestion"); }
    for k in ["tidy", "waiting", "cutRetry", "dropped"] { t.put(k, Value::Null); }
    fresh_list(t);
    if t.at("failure").s("stage") == "send" { t.put("failure", Value::Null); } // what you say now goes into the same box
    crate::flow::ready::cancel(t); t.put("armedAt", now()); t.put("expectedWake", Value::Null); t.put("turnOpen", true); t.put("turnBy", "reply"); t.put("selfBlocked", Value::Null); t.put("blocked", Value::Null);
    if t.at("failure").b("auth") { t.put("failure", Value::Null); } // a reply or a retry after a login problem is how "fixed" is said
    if !keep_intent { take_back_yes(t); }
    if t.at("review").is_object() && !t.at("review").b("stale") { t.obj_mut("review").put("stale", true); }
    if you { start_counts(t); }
    let app = if t.b("agent") { t.at("agent").clone() } else { t.at("app").clone() };
    t.put("stage", "working"); t.put("msg", ""); t.del("kind"); t.del("suggest"); t.del("question"); t.put("watch", Value::Null); t.put("app", app); t.put("since", now()); t.put("mergeFailed", false);
    Ok(())
}
/// Stop: the stage is set first and the pane's state_change_seq recorded, then the interrupt key is sent, so a late
/// hook cannot undo the stop; then what the agent started is ended, the agent kept (stop_ends.rs): `msg` says what went,
/// and what still runs for you to end. Your stop of a task that was asking you is you stepping in: its next round asks
/// again, once.
pub fn stop(id: &str) -> Res<Said> { stop_as(id, true).map(|(t, e)| say(t, e.said())) }
/// A stop's own words (`proj/12: stopped`), then what it ended and what still runs.
pub fn stopped(first: &str, msg: &str) -> String { if msg.is_empty() { first.to_string() } else { format!("{}. {msg}", first.trim_end_matches('.')) } }
/// The board's own stop (at a limit): not you stepping in, so a merge it was on its way to asks nothing more.
pub fn board_stop(id: &str) -> Res<Task> { stop_as(id, false).map(|(t, _)| t) }
/// A stop (`yours`: you stepping in), with what it ended beside the agent and what still runs (clear says it too).
pub(crate) fn stop_as(id: &str, yours: bool) -> Res<(Task, Ended)> {
    let cur = find(id)?;
    assert_unarchived(&cur)?;
    let cid = cur.t("id");
    if yours { crate::limits::budget::held(&cur)?; }
    let none = |t: Task| (t, Ended::default());
    if cur.s("stage") == "progress" { return update(&cid, |t| { t.put("stage", "todo"); t.put("app", Value::Null); t.put("msg", ""); Ok(Change::Write) }).map(none); }
    // Every attempt stops with its task; one that waits for a pick, or is being compared, simply stops there.
    if !cur.arr("attempts").is_empty() && !cur.b("picked") && ["attempts", "pick", "reviewing"].contains(&cur.s("stage")) {
        let (n, mut ended) = (now(), Ended::default());
        for c in attempts_of(&cur) { if ["works", "needs", "waits"].contains(&standing_of(&c, n)) { if let Ok((_, e)) = stop_as(c.s("id"), yours) { ended.add(e); } } }
        let t = update(&cid, |t| { t.put("stage", "stopped"); t.put("limiting", !yours); t.put("stoppedAt", now()); t.put("msg", ""); t.put("comparing", Value::Null); t.put("watch", Value::Null); Ok(Change::Write) })?;
        crate::runner::stop_runner(&t);
        if t.at("link").at("reviewer").b("pane") { flow::tabs::close_reviewer_tab(&flow::task::h(&t), &cid, t.at("link").at("reviewer")); }
        return Ok((get(&cid).unwrap_or(t), ended));
    }
    if !flow::task::is_agent_task(&cur) || ["queued", "after"].contains(&cur.s("stage")) {
        return update(&cid, |t| {
            let was_waiting = t.s("stage") == "after";
            if !is_agent_stage(t.s("stage")) && !was_waiting { crate::fail!("{} is not working.", t.s("id")); } // one that waits stops waiting
            let agent = flow::task::is_agent_task(t);
            t.put("stage", if agent { "stopped" } else { "todo" }); if !agent { t.put("app", Value::Null); } t.put("msg", "");
            if was_waiting { t.put("stoppedWaiting", true); } // a task that waits for this one is told it was stopped (after.rs)
            Ok(Change::Write)
        }).map(none);
    }
    let live = flow::live::assert_live(&cur).is_ok();
    let a = if live { flow::task::h(&cur).agent_get(cur.at("link").s("pane")).ok().flatten() } else { None };
    let t = update(&cid, |t| {
        let seq = a.as_ref().map(|a| a.at("state_change_seq").clone()).filter(|v| !v.is_null()).unwrap_or_else(|| if t.at("last").has("seq") { t.at("last").at("seq").clone() } else { json!(0) });
        if yours && (t.b("mergeIntent") || t.s("stage") == "approval") { t.put("requireApproval", true); }
        t.put("stage", "stopped"); t.put("limiting", !yours); t.put("stoppedAt", now()); t.put("stopSeq", seq); t.put("sawIdleAfterStop", false);
        crate::limits::budget::unmark(t);
        for k in ["expectedWake", "watch", "mergeIntent", "waiting", "limitStop"] { t.put(k, Value::Null); }
        t.put("turnOpen", false); t.put("msg", "");
        Ok(Change::Write)
    })?;
    crate::runner::stop_runner(&t);
    if crate::plan::open(&t) && t.at("plan").b("locked") { crate::plan::lock::set_locked(&cid, false); } // stopped in its plan step: writable again until it starts once more
    if let Some(a) = &a { if ["working", "blocked", "unknown"].contains(&a.s("agent_status")) { let _ = flow::task::h(&t).agent_keys(t.at("link").s("pane"), &[interrupt_key(t.s("agent"))]); } }
    let ended = if live { end_launched(&t, a.as_ref().map(|a| a.s("agent"))) } else { Ended::default() };
    if t.at("link").at("reviewer").b("pane") { flow::tabs::close_reviewer_tab(&flow::task::h(&t), &cid, t.at("link").at("reviewer")); }
    flow::sidebar::tell_sidebar(&t);
    Ok((get(&cid).unwrap_or(t), ended))
}
