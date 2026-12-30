//! The finish runner: an agent stopped. Did it say its work is finished (`report --state ready`, flow/ready.rs), that it
//! waits, or nothing? Then the pipeline, on its report alone: the stop is never judged from herdr's status or the saved
//! conversation, which give only what it said last and a provider error that cut it off. Started by the agent's own
//! turn-end hook (`turn-ended`) or by herdr's status hook; a report is taken only once herdr shows the agent at rest. A
//! finish runner that finds another unhandled event when it is done keeps its marker and processes that one too.
use super::hand_over::hand_over;
use super::model_refused;
use super::pipeline::pipeline;
use super::review::close_reviewer;
use super::shared::{fail, failure, last_lines, ms, FailHow};
use super::waiting::{stay, waits};
use crate::agents::{adapter, installed, kinds::kind, read_turn::Turn};
use crate::board::keys::key_name;
use crate::clock::now;
use crate::err::Res;
use crate::flow::{self, ready};
use crate::herdr::api::read_screen;
use crate::json::*;
use crate::limits::reached::{stop_at, tokens_over, StopHow};
use crate::runner::{is_aborted, release, Guard};
use crate::store::failures::{failure_patch, is_auth_failure};
use crate::store::files::{dir_of, marker, marker_alive};
use crate::store::handovers::{fresh_list, why_of};
use crate::store::marks::{count_mark, pending_events};
use crate::store::repos::cwd_of;
use crate::store::retries::{gave_up, retry_waits};
use crate::store::tasks::{get, one_line, update_wait, Change, Task};
use crate::submit::pending_sent;
use std::path::Path;

pub fn finish_job(id: &str, force: bool) {
    let mut first = true;
    loop {
        if !finish_once(id, first && force) { if !first { release(id, false); } return; } // a marker kept for an event that turned out not to be a worker's
        first = false;
        if !release(id, true) { return; }
    }
}
const IGNORES: [&str; 6] = ["todo", "progress", "done", "queued", "starting", "setup"];
fn newer(turn: Option<&Turn>, t: &Task) -> bool { turn.map(|x| x.pos > t.at("handled").i("pos")).unwrap_or(false) }
/// Its screen says that its program lost its login: the next agent takes over, or the task needs one. False: it does not.
fn login_lost(id: &str, g: &mut Guard, screen: &str) -> Res<bool> {
    if !is_auth_failure(screen) { return Ok(false); }
    if hand_over(id, g, "logged out", "")? { return Ok(true); }
    let mut f = failure("agent", "Needs a login", screen, ""); f.put("auth", true); f.put("msg", "Needs a login"); f.del("next");
    fail(g, f, FailHow::default())?;
    Ok(true)
}
/// What the status hook does when the human's turn ended without it seeing the start: the old approval, review and
/// counters no longer describe the work.
fn human_turn(t: &mut Task) {
    if t.at("chat").s("via") != "board" { crate::store::said_by::note_box(t.s("id")); } // the board's words in a chat are noted as they go in
    flow::chat::begin(t, "", false);
    t.del("etaWake");
    if t.b("mergeIntent") || t.s("stage") == "approval" { t.put("requireApproval", true); }
    t.put("mergeIntent", Value::Null);
    if t.at("review").is_object() && !t.at("review").b("stale") { t.obj_mut("review").put("stale", true); }
    fresh_list(t);
    let armed = if t.at("handled").b("at") { t.at("handled").i("at") } else { t.i("armedAt") };
    t.put("armedAt", armed); t.put("expectedWake", Value::Null); t.put("turnOpen", false);
    t.put("stage", "working"); t.put("msg", ""); t.del("kind"); t.put("mergeFailed", false);
    if t.at("failure").b("auth") { t.put("failure", Value::Null); }
}
fn sleep(ms: i64) { std::thread::sleep(std::time::Duration::from_millis(ms.max(0) as u64)); }
fn finish_once(id: &str, force: bool) -> bool {
    let Some(t) = get(id) else { return false };
    if !flow::task::is_agent_task(&t) { return false; }
    // Text typed into a running turn, and not taken yet: the turn that ended is not its answer.
    if t.b("sent") || t.b("unsent") { let a = flow::task::h(&t).agent_get(t.at("link").s("pane")).ok().flatten(); if pending_sent(&t, a.as_ref()) { return false; } }
    let session0 = t.t("session");
    let mine0 = |e: &Value| e.s("role") == "agent" && !(e.b("side") && e.s("session") != session0);
    // 1. Without an event, give herdr's screen guess time to correct itself.
    if !pending_events(&t).iter().any(mine0) { sleep(ms("HERDR_PROJECTS_SETTLE_MS", 5000)); }
    let mut ev: Option<Value> = None;
    let mut mine = false;
    let Ok(t) = update_wait(id, 10000, |t| {
        if t.at("runner").is_object() && t.at("runner").i("pid") != std::process::id() as i64 && marker_alive(t.at("runner")) { return Ok(Change::Keep); }
        let pending = pending_events(t);
        let session = t.t("session");
        ev = pending.iter().filter(|e| e.s("role") == "agent" && !(e.b("side") && e.s("session") != session)).last().cloned();
        if pending.is_empty() && (t.s("stage") != "working" || t.b("archivedAt")) { return Ok(Change::Keep); }
        // Every event up to here is now judged: accepted below, or dropped as a repeat, a side chat or a stale round.
        if !pending.is_empty() { let n = pending.iter().map(|e| e.i("n")).max().unwrap_or(0); t.put("eventsHandled", n); t.put("events", json!([])); }
        let skip = t.b("archivedAt") || match &ev { Some(e) => IGNORES.contains(&t.s("stage")) || (t.s("stage") == "stopped" && e.i("at") < t.i("stoppedAt") + 3000), None => t.s("stage") != "working" };
        if skip { return Ok(Change::Write); }
        mine = true;
        let mut m = marker(); m.put("job", "finish"); t.put("runner", m);
        Ok(Change::Write)
    }) else { return false };
    if !mine { return false; }
    let mut g = Guard::new(id);
    if let Err(e) = finish_steps(id, &mut g, t, ev, force) {
        if !is_aborted(&e) { let _ = fail(&mut g, failure("workflow", "The finish line failed", &e.msg, "Investigate the error, then finish again."), FailHow::default()); }
        else { close_reviewer(id); }
    }
    true
}
fn finish_steps(id: &str, g: &mut Guard, mut t: Task, ev: Option<Value>, _force: bool) -> Res<()> {
    let api = flow::task::h(&t);
    let k = t.t("agent");
    let ver = installed::version_of(&k);
    let pane = t.at("link").t("pane");
    let a = api.agent_get(&pane)?;
    let (comp, seq, term) = (a.as_ref().map(|a| a.at("completion_seq").clone()).unwrap_or(Value::Null), a.as_ref().map(|a| a.at("state_change_seq").clone()).unwrap_or(Value::Null), a.as_ref().map(|a| a.at("terminal_id").clone()).unwrap_or(Value::Null));
    let note = flow::task::note_stat(&t);
    let fresh_note = note.filter(|n| n.0 > t.f("armedAt") && json!(n.0) != *t.at("handled").at("note") && n.0 != t.at("handled").f("note"));
    let reads = kind(&k).map(|x| x.reads_turn).unwrap_or(false);
    let seen = || obj(json!({ "comp": comp, "seq": seq, "term": term }));
    // 2. Only the agent's own report ends its work (flow/ready.rs). While herdr shows it at work its turn goes on (a
    //    Stop hook that blocks, a notice its program put in): nothing is decided, and the next stop decides.
    if a.as_ref().map(|a| ["working", "blocked"].contains(&a.s("agent_status"))).unwrap_or(false) { return Ok(()); }
    let mut ready = ready::pending(&t);
    // The saved conversation, read for what the agent said last and for a provider error that cut it off. The hook can
    // fire before the last message is on disk: without a report, re-read for up to ten seconds for a newer turn.
    let mut session = if let Some(e) = ev.as_ref().filter(|e| e.b("session")) { e.t("session") } else { t.t("session") };
    if session.is_empty() && ev.is_none() && adapter::can_find_session(&k) {
        if let Some(s) = adapter::find_session(&k, &cwd_of(&t), if t.b("startedAgentAt") { t.i("startedAgentAt") } else { t.i("armedAt") }, &crate::delegate::task_line(&t)) { session = s.clone(); let _ = update_wait(id, 10000, |t| { t.put("session", s.clone()); Ok(Change::Write) }); }
    }
    let file = ev.as_ref().and_then(|e| e.so("file").map(String::from)).or_else(|| t.so("transcript").map(String::from));
    let until = now() + if ready || ev.is_none() { 0 } else { ms("HERDR_PROJECTS_READ_MS", 10000) };
    let mut turn: Option<Turn>;
    loop {
        turn = installed::read_turn_of(&k, file.as_deref().map(Path::new), &session, &cwd_of(&t), false);
        if newer(turn.as_ref(), &t) && turn.as_ref().map(|x| x.finished || !x.error.is_empty()).unwrap_or(false) { break; }
        if now() >= until { break; }
        sleep(400);
    }
    crate::refusals::keep(&t, turn.as_ref().and_then(|x| x.file.as_deref()).or(file.as_deref().map(Path::new)), &session);
    // When the turn its conversation ends in began: its last prompt. A long turn has it further back than the end read,
    // or its last line alone is longer than that end: then the whole file is read for it, that once (with a report to
    // judge only).
    let began = match &turn {
        Some(x) if x.began > 0 || !ready => x.began,
        _ if ready => installed::read_turn_of(&k, turn.as_ref().and_then(|x| x.file.as_deref()).or(file.as_deref().map(Path::new)), &session, &cwd_of(&t), true).map(|w| w.began).unwrap_or(0),
        _ => 0,
    };
    // A prompt in its conversation after its `ready` (a turn typed in its terminal, whose start herdr's readings missed):
    // that report was an older turn's and no longer stands; the agent reports again (flow/ready.rs).
    if ready && ready::outlived(&t, began) { t = update_wait(id, 10000, |t| { ready::cancel(t); Ok(Change::Write) })?; ready = false; }
    // herdr cannot tell if it is at rest (Codex), and no turn-end report came after the `ready`: the stop it reported
    // before is this turn's only if its conversation says so, its last turn finished and begun before that stop.
    let unseen = a.as_ref().map(|a| ["unknown", ""].contains(&a.s("agent_status"))).unwrap_or(false) && !ev.as_ref().is_some_and(|e| e.i("at") >= t.at("ready").i("at")) && t.at("hooked") != &json!(false);
    // It waits for that turn's own end (its turn-end report); herdr's readings no longer ask again (hook.rs).
    if ready && unseen && !turn.as_ref().is_some_and(|x| x.finished && began <= t.i("restAt")) { let _ = update_wait(id, 10000, |t| { if t.at("ready").is_object() { t.obj_mut("ready").put("held", true); } Ok(Change::Write) }); return Ok(()); }
    if ev.is_some() { if reads { let _ = count_mark(&format!("reader:{k}"), &ver, turn.is_some()); } let _ = count_mark(&format!("hook:{k}"), &ver, true); }
    // A turn newer than the one handled, ended in an error or cut off: nobody's report can follow it.
    let cut = turn.as_ref().filter(|x| newer(Some(x), &t) && (ev.is_some() || x.pos > t.i("armedAt")) && (!x.error.is_empty() || x.stop == "length" || x.stop == "refusal")).is_some();
    if !cut && !ready::at_rest(&t, a.as_ref(), ev.as_ref()) { return Ok(()); } // herdr cannot tell, and nothing says it stopped
    if a.is_none() && !ready && !cut { return Ok(()); } // the agent exited: only its real last error says why
    // It said that it waits for the human, then stopped: that is not a finish.
    // Not when your answer went into its box since it asked (typed_answer.rs): that turn was yours, even unseen by herdr.
    let yours = ev.as_ref().and_then(|_| crate::typed_answer::yours(&t, false));
    if waits(&t) && yours.is_none() { stay(id, &t, turn.as_ref(), seen(), &ev.as_ref().map(|e| e.t("session")).unwrap_or_default()); return Ok(()); }
    // A turn that ended in a stage other than "working" was the human's, typed in the agent's own terminal.
    if ev.is_some() && t.s("stage") != "working" { t = update_wait(id, 10000, |t| { if let Some(y) = &yours { y.take(t); } human_turn(t); Ok(Change::Write) })?; drop(yours); flow::sidebar::tell_sidebar(&t); close_reviewer(id); }
    // A conversation (chat only, or a chat with reviewed work) is the human's: each of its stops is handled as one.
    let chatting = crate::chat_only::is_chat(&t) || t.at("chat").is_object();
    let take = ready && !chatting;
    // Only for what it said: a turn that did not end, or one already handled, says nothing new.
    turn = turn.filter(|x| if take { x.error.is_empty() && x.finished } else { cut || x.finished });
    // A stop seen: its own turn-end report, a closing note, a newer finished turn, or herdr's count of finished turns,
    // unless that count is the answer to a dialog before its first prompt (`owedTurn`, hook.rs).
    let counted = !comp.is_null() && comp != *t.at("handled").at("comp");
    let stopped = ev.is_some() || fresh_note.is_some() || newer(turn.as_ref(), &t) || (counted && !t.has("owedTurn"));
    if !ready && !cut && (!stopped || t.b("unsent")) {
        // Nothing says it stopped: herdr's count was the answer to a dialog (that count is taken), or nothing moved, or
        // what the board typed in never reached the agent (submit.rs): that is told by itself.
        if counted { let c = comp.clone(); update_wait(id, 10000, |t| { t.obj_mut("handled").put("comp", c.clone()); t.del("owedTurn"); Ok(Change::Write) })?; }
        return Ok(());
    }
    g.expect(&t, &[]);
    // 3. What the agent said, and why it stopped.
    let wake = t.at("expectedWake").clone();
    let handled = json!({ "comp": comp, "seq": seq, "term": term, "note": fresh_note.as_ref().map(|n| json!(n.0)).unwrap_or_else(|| t.at("handled").at("note").clone()), "at": now(),
        "msg": turn.as_ref().map(|x| json!(x.id)).unwrap_or_else(|| t.at("handled").at("msg").clone()), "pos": turn.as_ref().map(|x| json!(x.pos)).unwrap_or_else(|| if t.at("handled").has("pos") { t.at("handled").at("pos").clone() } else { json!(0) }) });
    let ev_session = ev.as_ref().map(|e| e.t("session")).unwrap_or_default();
    let ready_n = t.at("ready").at("n").clone();
    let keep = |t: &mut Task| {
        t.put("handled", handled.clone());
        if ready { t.obj_mut("handled").put("ready", ready_n.clone()); } // taken, by the finish line or the chat
        t.put("turnOpen", false); t.put("turnBy", Value::Null);
        flow::live::see_terminal(t, &text(&term));
        if let Some(x) = &turn {
            if !x.said.is_empty() { t.put("said", x.said.clone()); }
            if let Some(u) = &x.usage { t.put("usage", serde_json::to_value(u).unwrap_or(Value::Null)); }
            if !x.model.is_empty() { t.put("model", x.model.clone()); }
            t.put("transcript", x.file.as_ref().map(|f| json!(f.display().to_string())).unwrap_or(Value::Null));
        }
        if !ev_session.is_empty() { t.put("session", ev_session.clone()); }
    };
    if let Some(x) = turn.as_ref().filter(|_| !take && cut) {
        let why = if !x.error.is_empty() { x.error.clone() } else if x.stop == "length" { "The agent's reply was cut off: it ran out of room (context or output limit).".into() } else { "The model refused to continue.".into() };
        g.set(&keep)?;
        crate::limits::quota_told::measure(id, &k, &x.error, now());
        // Counted while the task names its conversation: at its tokens nothing is retried, nobody takes over, no quota starts it.
        if let Some((limit, used)) = tokens_over(id, "agent") { stop_at(id, "tokens", &limit, used, StopHow::default()); return Ok(()); }
        // A passing provider error is nobody's to fix: the board waits and tells the agent to carry on, a few times with
        // growing waits, before it gives up. A turn that was itself such a retry counts on from the one before.
        let tries = if wake.s("reason") == "retry" && wake.b("tries") { wake.i("tries") } else { t.at("cutRetry").i("tries") };
        let waits_ms = retry_waits();
        if x.passing && tries < waits_ms.len() as i64 {
            let keep_intent = (wake.b("keepIntent") || t.at("cutRetry").b("keepIntent")) && t.b("mergeIntent");
            let mut f = failure("agent", "Agent cut off", &format!("{why}\n\nThe {}. That passes by itself: the board tells the agent to carry on, up to {} times with growing waits.", gave_up("agent", &x.reason, 1), waits_ms.len()), &format!("Nothing: the board tells the agent to continue by itself. Reply or press {} to do it now.", key_name("sendBack")));
            f.put("auth", false); f.put("agentCanFix", true);
            let w = g.set(|t| {
                t.put("stage", "failed"); t.put("msg", format!("Agent stopped: {}", one_line(&why, 200)));
                if !keep_intent { t.put("mergeIntent", Value::Null); }
                for (k, v) in failure_patch(&f) { t.insert(k, v); }
                let at = t.at("failure").at("at").clone();
                t.put("waiting", json!({ "who": "agent", "reason": x.reason, "error": one_line(&why, 400), "until": now() + waits_ms[tries as usize], "tries": tries + 1, "keepIntent": keep_intent, "for": at }));
            })?;
            flow::sidebar::tell_sidebar(&w);
            return Ok(());
        }
        // Its model was refused: the program again on its own default model, once (finish/model_refused.rs).
        let refused = if x.error.is_empty() || x.auth || x.passing { None } else { crate::agents::model_refused::read(&k, &x.error) };
        if let Some(r) = &refused { if model_refused::on_default(id, g, &t, r)? { return Ok(()); } }
        // It cannot go on: the next agent on `worker.fallback` takes the task over; with nobody left it waits for you.
        let hw = if let Some(r) = &refused { r.plain.clone() } else if !x.error.is_empty() { why_of(&why, x.auth, x.passing, &x.reason, tries + 1, now()) } else if x.stop == "length" { "it ran out of room (context or output limit)".into() } else { "its model refused to continue".into() };
        // At its weekly limit it waits for the reset, when the board carries it on (limits/usage_tick.rs): no one takes over.
        let waits_reset = !x.error.is_empty() && crate::limits::usage_tick::auto() && crate::limits::usage::limit_in(&x.error).as_deref() == Some(crate::limits::usage::WEEKLY);
        if !waits_reset && hand_over(id, g, &hw, "")? { return Ok(()); }
        if let Some(r) = &refused { return model_refused::fail_refused(g, &t, r, &why); }
        if x.passing {
            let gu = format!("{}. ", gave_up("agent", &x.reason, tries + 1));
            let mut f = failure("agent", "Agent stopped", &format!("{}{}The board told it to carry on each time and has stopped trying.\n\nIts error:\n{why}", gu[..1].to_uppercase(), &gu[1..]), &format!("Wait for the provider to recover (or choose another model), then reply or press {} to tell the agent to continue.", key_name("sendBack")));
            f.put("auth", false); f.put("agentCanFix", true); f.put("msg", format!("Agent stopped: {gu}Its error: {}", one_line(&why, 200)));
            fail(g, f, FailHow::default())?;
            return Ok(());
        }
        let auth = !x.error.is_empty() && x.auth;
        let mut f = failure("agent", if x.auth { "Needs a login" } else { "Agent stopped" }, &format!("{why}{}", if !x.said.is_empty() && x.said != why { format!("\n\nIts last message:\n{}", x.said) } else { String::new() }), &format!("Fix what it reports, then reply or press {} to tell the agent to continue.", key_name("sendBack")));
        f.put("auth", auth); f.put("agentCanFix", true); f.put("msg", if x.auth { "Needs a login".to_string() } else { format!("Agent stopped: {}", one_line(&why, 200)) });
        fail(g, f, FailHow::default())?;
        return Ok(());
    }
    if t.b("cutRetry") { g.set(|t| t.put("cutRetry", Value::Null))?; } // the turn ended by itself: a later cut-off counts again
    // What it said: its report's summary, else its last message of this turn, else its closing note, else what it said before.
    let summary = t.at("ready").t("msg");
    let said = if ready && !summary.trim().is_empty() { summary } else if let Some(x) = turn.as_ref().filter(|x| newer(Some(x), &t)) { x.said.clone() } else if let Some(n) = &fresh_note { n.1.clone() } else { t.t("said") };
    if let Some(n) = &fresh_note { let _ = std::fs::write(dir_of(id).join("closing.md"), format!("{}\n", n.1)); }
    let agent_session = a.as_ref().map(|a| a.at("agent_session").t("value")).unwrap_or_default();
    let report = t.at("ready").t("text"); // with its lines: what a pull request opened for this work says (pr_body.rs)
    g.set(|t| { keep(t); if ready { super::pr_body::keep(t, &report); } t.put("expectedWake", Value::Null); t.put("said", said.clone()); if !agent_session.is_empty() && !t.b("session") { t.put("session", agent_session.clone()); } })?;
    // The task's tokens, counted now that the turn has ended: at its limit it stops here, with this turn's work kept.
    if let Some((limit, used)) = tokens_over(id, "agent") { stop_at(id, "tokens", &limit, used, StopHow::default()); return Ok(()); }
    if t.b("etaWake") && !ready { return Ok(()); } // the agent asked to be woken instead of ending the work
    // Its words on its screen, not its frames. A login it lost, said there, is told at once.
    let words = || last_lines(&crate::agents::screen_text::agent_words(&read_screen(&api, &pane, a.as_ref().map(|a| a.s("agent_status")), 60)), 12);
    // A chat whose turn left nothing to read may have lost its login: told, never a rest.
    if crate::chat_only::is_chat(&t) && fresh_note.is_none() && !newer(turn.as_ref(), &t) && login_lost(id, g, &words())? { return Ok(()); }
    if super::chat_only::turn_over(g, &said)? { return Ok(()); } // a chat-only task: it rests, or waits for your answer
    if super::chat::after_turn(g)? { return Ok(()); } // a chat with reviewed work: kept as it was, or reviewed once you are done
    if !ready {
        // 4. No report: nothing starts. The row says so ("At rest, no report", state.rs, from `restAt`) and, after
        //    `board.stuckAfter`, that it is stuck, where the finish key finishes it as it is (actions/finish_stuck.rs).
        //    Its words on its screen are kept for the task panel.
        let screen = words();
        g.set(|t| { super::work_note::rested(t, &said); t.put("restAt", now()); t.put("screen", screen.clone()); })?;
        login_lost(id, g, &screen)?;
        return Ok(());
    }
    pipeline(id, g, &said, wake.b("keepIntent"), wake.s("reason"), None)
}
