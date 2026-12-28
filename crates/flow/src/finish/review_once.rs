//! One review: the reviewer started in its own tab, its brief typed in once it is up, then waited for until its
//! verdict file appears (or its turn ends without one), and what it changed put back.
use super::review::{close_reviewer, given_up, Reviewed};
use super::review_brief::{read_verdict, Brief};
use super::review_fallback::{reviewer_now, Cut};
use super::review_screen::last_screen;
use super::shared::{ms, review_until, timed_out};
use crate::agents::{adapter, helpers::still_at_work, installed, start, start_failed};
use crate::clock::now;
use crate::delegate::{launch_extras, rules::task_line_as};
use crate::err::Res;
use crate::flow;
use crate::gate;
use crate::json::*;
use crate::runner::{is_aborted, Guard};
use crate::store::files::artifacts_dir;
use crate::store::handovers::{handover_line, last_handover, log_handover};
use crate::store::marks::pending_events;
use crate::store::repos::{cwd_of, folder_of, git_out};
use crate::store::reviews::{keep_saved_review, review_history, review_round};
use crate::store::settings::values::agent_of;
use crate::store::tasks::{get, update_wait, Change};
use crate::turn::why_stopped;
use std::path::{Path, PathBuf};

/// A look that is no round of the task's reviews: at a plan (plan/review.rs), or the fidelity QA (qa.rs), which has a
/// verdict of its own (`read`). `brief`: what it is told. `risk`: the pass on a risky task's risks (risk_review.rs), at
/// its own effort (`reviewer.riskEffort`), which its verdict keeps as `effort`.
#[allow(clippy::type_complexity)]
pub struct Plan { pub brief: Box<dyn Fn(&Obj, &Path) -> String>, pub read: Option<Box<dyn Fn(&str) -> Res<Option<Obj>>>>, pub risk: Option<String> }
fn sleep(ms: i64) { std::thread::sleep(std::time::Duration::from_millis(ms.max(0) as u64)); }
#[allow(clippy::too_many_arguments)]
pub fn review_once(id: &str, g: &mut Guard, text: &str, change: Option<&Value>, to_land: bool, ch: &Obj, check: &str, plan: Option<&Plan>, refused: &str) -> Res<Reviewed> {
    // One that just took the review over says so on the row until the Watcher has a line of it.
    let qa = plan.is_some_and(|p| p.read.is_some());
    let risk = plan.and_then(|p| p.risk.clone());
    let mut t = g.set(|t| {
        let took = last_handover(t, "reviewer");
        let keep = took.map(|h| t.s("msg") == handover_line(&h)).unwrap_or(false);
        if !keep { t.put("msg", if risk.is_some() { "Risk review" } else if qa { "Fidelity QA" } else if plan.is_some() { "The reviewer checks the plan" } else { "Under review" }); }
        t.put("stage", "reviewing"); t.put("watch", Value::Null); t.put("waiting", Value::Null); t.put("reviewAt", now());
    })?;
    g.allow(&["reviewneeds"]);
    let api = flow::task::h(&t);
    let folder = cwd_of(&t);
    let dir = flow::task::review_dir(&t);
    let verdict_file = dir.join("verdict.json");
    // The folder is emptied before the reviewer starts. It is the task's own, in the board's data folder.
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir)?;
    // The configured reviewer program may not be installed here: review with the working agent's kind instead, on that
    // kind's own default model and effort. Or, with a `reviewer.fallback`, the first on that list that is installed.
    let who = start::role_of("reviewer", &|n| ch.at(n).clone());
    let (now_agent, stand_in) = reviewer_now(&t, ch);
    let on = agent_of(&now_agent);
    let (mut rkind, mut rmodel, mut reffort, mut by) = (on.kind.clone(), on.model.clone(), risk.clone().unwrap_or_else(|| who.effort.clone()), now_agent.clone());
    if !installed::installed(&rkind) && installed::installed(t.s("agent")) { rkind = t.t("agent"); rmodel = String::new(); if risk.is_none() { reffort = String::new(); } by = rkind.clone(); }
    // A stand-in for a program that is not installed is a hand-over like any other.
    if !stand_in.is_empty() { g.set(|t| { let h = log_handover(t, "reviewer", ch.s("reviewer.agent"), &now_agent, &format!("{stand_in} is not installed here")); t.put("reviewerOn", now_agent.clone()); t.put("msg", handover_line(&h)); })?; }
    let round = if plan.is_some() { 0 } else { t.i("reviewRound") + 1 };
    let other = by != ch.s("reviewer.agent");
    let note = if rkind != who.kind && !t.b("reviewerOn") && stand_in.is_empty() { Some(format!("reviewed by {rkind}: {} is not installed here", who.kind)) } else { None };
    let was = t.t("reviewSession"); // a review started again: the conversation of the try before is not this one's
    t = g.set(|t| { if plan.is_none() { keep_saved_review(t); t.put("reviewRound", round); } t.put("reviewSession", Value::Null); let f = t.obj_mut("fallbacks"); match &note { Some(n) => f.put("reviewer", n.clone()), None => f.del("reviewer") } })?;
    // From the second round of a send-back on, the reviewer checks the earlier findings instead of starting over.
    let before: Vec<Value> = if plan.is_some() { vec![] } else { review_history(&t).into_iter().filter(gate::is_tagged).collect() };
    // After a review that passed, only what changed since is read (review_since.rs); after pull request feedback the
    // earlier findings are kept, though a reply that sent it back set the counters to 0.
    let since = if to_land && plan.is_none() { super::review_since::since_of(&t, &change.map(|c| c.t("head")).unwrap_or_default()) } else { None };
    let earlier: Option<Vec<Value>> = if (t.i("reviewRounds") > 0 || t.i("prRounds") > 0) && !before.is_empty() { Some(before.last().unwrap().arr("findings").to_vec()) } else { None };
    let used: Vec<String> = before.iter().flat_map(|e| e.arr("findings").iter().filter(|f| !f.b("board")).map(|f| f.t("id")).collect::<Vec<_>>()).collect();
    if plan.is_none() { crate::refusals::join(&t); }
    use crate::store::reviews::recommendations;
    let choices = if plan.is_none() { recommendations::evidence(&t)? } else { None };
    let body = match plan { Some(p) => (p.brief)(&t, &dir), None => super::review_brief::review_brief_with_choices(&t, &Brief { text, change, to_land, ch, earlier: earlier.as_deref(), check, since: since.as_deref() }, choices.as_deref()) };
    let brief = format!("{}\n\n{body}{}", task_line_as(&t, "reviewer", round), if who.instructions.is_empty() { String::new() } else { format!("\n\n{}", start::own_words(&who.instructions)) });
    let head = if to_land { change.map(|c| c.t("head")).unwrap_or_default() } else { String::new() };
    let brief = if refused.is_empty() { brief } else { format!("{brief}\n\nThe verdict of this review was refused, and it starts over: {refused}.") };
    let mut opened: Option<Value> = None; // its tab, as link.reviewer keeps it
    let (mut error, mut review, mut auth, mut cut, mut ended): (String, Option<Obj>, bool, Option<Cut>, bool) = (String::new(), None, false, None, false);
    let mut turned_down = false;
    let run = (|| -> Res<()> {
        installed::pre_trust(&rkind, &if t.b("root") { PathBuf::from(t.s("root")) } else { folder_of(t.s("id")) }, &folder, &who.access);
        close_reviewer(id); // a tab left over from an interrupted round
        // Its own tab, never focused: the human stays where they are, and the agent's tab and the board keep their size.
        let label = if risk.is_some() { Some(flow::tabs::RISK_TAB) } else if qa { Some(flow::tabs::QA_TAB) } else if plan.is_some() { Some(flow::tabs::PLAN_REVIEW_TAB) } else { None };
        let made = flow::tabs::open_reviewer_tab(&api, &t, round, if other { &rkind } else { "" }, &folder.display().to_string(), &crate::temp::task_env(&t), label)?;
        let pane = made.pane.clone();
        let mine = json!({ "pane": made.pane, "tab": made.tab, "terminal": made.terminal, "space": made.space, "kind": rkind, "qa": qa });
        opened = Some(mine.clone());
        let taken: Vec<String> = api.agents().unwrap_or_default().iter().map(|a| a.t("name")).filter(|n| !n.is_empty()).collect();
        let base = if t.at("link").b("agent") { t.at("link").t("agent") } else { format!("sw-task-{}", t.t("n")) };
        let mut name: String = format!("{base}-{}", if risk.is_some() { "k" } else if qa { "q" } else { "r" }).chars().take(32).collect();
        if taken.contains(&name) { name = format!("{}-{:04}", name.chars().take(27).collect::<String>(), now() % 10000); }
        let started_at = now(); // a turn-end report older than this is from a try of this review that was cut off
        let x = launch_extras(&t, "reviewer", &rkind, round, "", None)?;
        t = g.set(|t| { let l = t.obj_mut("link"); l.put("reviewer", mine); l.obj_mut("reviewer").put("agent", name.clone()); t.put("reviewSession", x.session.clone().map(Value::String).unwrap_or(Value::Null)); })?;
        flow::sidebar::tell_sidebar(&t); // the reviewer's pane has its entry in herdr's sidebar from the start
        let opts = |hook: Vec<String>| start::StartOpts { model: rmodel.clone(), effort: reffort.clone(), fast: Some(who.fast), access: who.access.clone(), session: x.session.clone().unwrap_or_default(), extra: hook, folder: folder.clone(), ..Default::default() };
        let start_with = |hook: Vec<String>| -> Res<()> {
            let args = start::start_args(&rkind, &opts(hook))?;
            let r = if plan.is_some() && !qa { crate::plan::sandbox::start_program(&api, &get(id).unwrap_or(t.clone()), &name, &rkind, &pane, &args, "reviewer") } else { api.agent_start(&name, &rkind, &pane, &args, 60000).map(|_| ()) };
            match r { Ok(()) => { crate::submit::settle(&api, &pane, &std::iter::once(crate::agents::kinds::program(&rkind).to_string()).chain(args).collect::<Vec<_>>().join(" ")); Ok(()) } Err(e) if e.code == "agent_not_ready" => Ok(()),
                Err(e) => Err(start_failed::say(&api, &start_failed::Start { kind: &rkind, setting: "reviewer.agent", again: "retry the review" }, &pane, &e.message, &crate::store::files::dir_of(id).join("runner.log")).into()) }
        };
        if let Err(e) = start_with(x.hook.clone()) { if x.hook.is_empty() { return Err(e); } start_with(vec![])?; } // once more without the hook arguments
        let tl = task_line_as(&t, "reviewer", round);
        let mark_cell: std::cell::RefCell<Option<Value>> = std::cell::RefCell::new(None);
        let brief_shown = || -> Option<bool> {
            let s = get(id).map(|c| c.t("reviewSession")).filter(|s| !s.is_empty()).or_else(|| adapter::find_session_but(&rkind, &folder, started_at, &tl, &was))?;
            mark_cell.borrow().as_ref().and_then(|m| crate::submit::shown(&rkind, None, &s, &folder, m, &brief))
        };
        let reads = crate::agents::kinds::kind(&rkind).map(|k| k.reads_turn).unwrap_or(false);
        let until = review_until(ch);
        let every = ms("HERDR_PROJECTS_POLL_MS", 3000);
        let (mut sent, mut sent_at, mut quiet_since, mut comp_at_send) = (false, 0i64, 0i64, Value::Null);
        let mut waited: Vec<i64> = vec![]; // its own turn-end reports while its helpers were still at work
        // Its turn ended while helpers it started are still at work (agents/helpers.rs): their answers start it again.
        let helpers_at_work = |ev: Option<&Value>| { let w = why_stopped(&get(id).unwrap_or(t.clone()), "reviewer", ev); w.turn.as_ref().map(|x| x.error.is_empty()).unwrap_or(false) && still_at_work(&w.kind, w.turn.as_ref(), started_at) };
        // The reviewer ended its turn with no verdict. Its saved conversation says why.
        let mut no_verdict = |ev: Option<&Value>, or: &str| -> String {
            let mut w = why_stopped(&get(id).unwrap_or(t.clone()), "reviewer", ev);
            let until = now() + ms("HERDR_PROJECTS_READ_MS", 5000);
            while ev.is_some() && w.can_read && !w.turn.as_ref().map(|x| x.finished || !x.error.is_empty()).unwrap_or(false) && now() < until { sleep(400); w = why_stopped(&get(id).unwrap_or(t.clone()), "reviewer", ev); }
            auth = w.turn.as_ref().map(|x| x.auth).unwrap_or(false);
            if let Some(x) = w.turn.as_ref().filter(|x| !x.error.is_empty()) { cut = Some(Cut { passing: x.passing, reason: x.reason.clone(), error: x.error.clone() }); return format!("the reviewer stopped: {}", x.error); }
            if !or.is_empty() { return or.to_string(); }
            format!("the reviewer finished without a verdict{}", w.turn.as_ref().filter(|x| x.finished && !x.said.is_empty()).map(|x| format!(". Its last message: {}", x.said.chars().take(1500).collect::<String>())).unwrap_or_default())
        };
        loop {
            g.check()?;
            // The verdict file appearing is the finish signal.
            if verdict_file.exists() {
                sleep(every.min(300)); // let the write complete
                match std::fs::read_to_string(&verdict_file).map_err(crate::err::Error::from).and_then(|raw| match plan.and_then(|p| p.read.as_ref()) { Some(read) => read(&raw), None => read_verdict(&raw, &head, earlier.as_deref(), &used, plan.is_some()) }) {
                    Ok(Some(mut rv)) => {
                        if let Some(evidence) = &choices {
                            let current = g.check()?;
                            let (digest, report) = recommendations::publish(&current, evidence, || crate::review_page::artifact_base(id))?;
                            rv.put("choiceReport", report);
                            rv.put(recommendations::FINGERPRINT, digest);
                        }
                        review = Some(rv);
                        break;
                    }
                    Ok(None) => { let _ = std::fs::remove_file(&verdict_file); }
                    Err(e) => { turned_down = (!qa || risk.is_some()) && e.kind == crate::err::Kind::Refused; error = crate::text::squash(&e.msg).chars().take(400).collect(); if error.is_empty() { error = "no valid verdict".into(); } ended = qa && !turned_down; break; } // a QA that left something out is asked once more
                }
            }
            if until.is_some_and(|u| now() > u) { error = timed_out("review", ch); break; }
            let cur = get(id).ok_or("the task is gone")?;
            // The reviewer's own turn-end report for this round, and still no verdict: the review failed, at once.
            let rev = pending_events(&cur).into_iter().find(|e| e.s("role") == "reviewer" && e.i("round") == round && !e.b("side") && e.i("at") >= started_at && !waited.contains(&e.i("n")));
            if let Some(r) = &rev { if r.b("session") && !cur.b("reviewSession") { let s = r.t("session"); let _ = update_wait(id, 10000, |t| { t.put("reviewSession", s.clone()); Ok(Change::Write) }); } }
            if let (Some(r), true) = (&rev, sent) {
                sleep(every.min(1500));
                if verdict_file.exists() { continue; }
                if helpers_at_work(Some(r)) { waited.push(r.i("n")); continue; }
                error = no_verdict(Some(r), ""); ended = true; break;
            }
            let a = api.agent_get(&pane).ok().flatten();
            if a.is_none() && sent { let gone = api.pane_get(&pane).is_none(); error = no_verdict(None, if gone { "the reviewer's terminal was closed" } else { "the reviewer exited without a verdict" }); ended = true; break; }
            if a.is_none() && api.pane_get(&pane).is_none() { error = "the reviewer's terminal was closed".into(); break; }
            // herdr status is used only to notice a reviewer that is blocked: "review needs you".
            let blocked = a.as_ref().map(|a| a.s("agent_status") == "blocked").unwrap_or(false);
            if blocked && cur.s("stage") == "reviewing" { g.set(|t| { t.put("stage", "reviewneeds"); t.put("msg", "The reviewer shows a dialog: open it and answer"); })?; g.allow(&["reviewing"]); }
            else if !blocked && cur.s("stage") == "reviewneeds" { g.set(|t| { t.put("stage", "reviewing"); t.put("msg", "Under review"); })?; g.allow(&["reviewneeds"]); }
            let at_rest = a.as_ref().map(|a| a.s("agent_status") == "idle" || a.s("agent_status") == "done").unwrap_or(false);
            if !sent && at_rest {
                match crate::submit::hand(&api, &pane, &brief) { Ok(m) => { crate::store::said_by::note_board(id, &brief); comp_at_send = a.as_ref().map(|a| a.at("completion_seq").clone()).unwrap_or(Value::Null); *mark_cell.borrow_mut() = m; sent = true; sent_at = now(); } Err(e) => { if e.code != "agent_blocked" && e.code != "agent_not_ready" { sent = true; sent_at = now(); } } }
            } else if mark_cell.borrow().is_some() && a.is_some() {
                // The brief was typed: did the reviewer start on it? If not, enter is pressed again; never typed twice.
                let mut m = mark_cell.borrow().clone().unwrap();
                let r = crate::submit::look(&api, &pane, &mut m, Some(&brief_shown));
                *mark_cell.borrow_mut() = Some(m);
                if r == "took" || r == "unknown" { *mark_cell.borrow_mut() = None; }
                else if r == "lost" { error = "the reviewer did not start: its brief sits unsent in its box".into(); break; }
            } else if sent && !reads && at_rest && a.as_ref().map(|a| a.at("completion_seq") != &comp_at_send && !a.at("completion_seq").is_null()).unwrap_or(false) && now() - sent_at > ms("HERDR_PROJECTS_ENDED_MS", 5000) {
                // A program whose conversation the board does not read: herdr saw it finish a turn since the brief, and
                // still no verdict 15 seconds later.
                if quiet_since == 0 { quiet_since = now(); }
                if now() - quiet_since > ms("HERDR_PROJECTS_QUIET_MS", 15000) && !verdict_file.exists() { error = no_verdict(None, ""); ended = true; break; }
            } else if sent && !reads && !at_rest { quiet_since = 0;
            } else if sent && a.is_some() && reads && now() - sent_at > ms("HERDR_PROJECTS_ENDED_MS", 5000) {
                // No hook: "idle" alone never fails a review. Only its saved conversation ending in a finished message or
                // an error, and still no verdict 15 seconds later, does.
                let mut session = cur.t("reviewSession");
                if session.is_empty() { if let Some(s) = adapter::find_session_but(&rkind, &folder, started_at, &tl, &was) { session = s.clone(); let _ = update_wait(id, 10000, |t| { t.put("reviewSession", s.clone()); Ok(Change::Write) }); } }
                let turn = if session.is_empty() { None } else { installed::read_turn_of(&rkind, None, &session, &folder, false) };
                match turn {
                    Some(x) if x.pos > sent_at && (x.finished || !x.error.is_empty()) && !(x.error.is_empty() && still_at_work(&rkind, Some(&x), started_at)) => {
                        if quiet_since == 0 { quiet_since = now(); }
                        if now() - quiet_since > ms("HERDR_PROJECTS_QUIET_MS", 15000) && !verdict_file.exists() { error = no_verdict(None, ""); ended = true; break; }
                    }
                    _ => quiet_since = 0,
                }
            }
            sleep(every);
        }
        Ok(())
    })();
    if let Err(e) = run {
        if is_aborted(&e) { if let Some(o) = &opened { flow::tabs::close_reviewer_tab(&api, id, o); } return Ok(given_up(id, &e.msg)); }
        error = crate::text::squash(&e.msg).chars().take(400).collect();
    }
    // No verdict: what is on its screen says what stopped it (a dialog herdr did not see as one), read before its tab closes.
    let screen = match (&opened, &review, &cut) { (Some(o), None, None) => last_screen(&api, o.s("pane")), _ => String::new() };
    if review.is_none() { crate::store::runner_log::note(id, &format!("review ended with no verdict: {}", if error.is_empty() { "no valid verdict" } else { &error })); }
    // Put back anything the reviewer changed: what you approve is exactly what the agent committed. Not while you chat
    // with the agent: what changed may be its (flow/chat.rs), and the end of its turn decides.
    if to_land && !get(id).map(|c| crate::flow::chat::during(&c)).unwrap_or(false) && (flow::git::head_of(&folder) != head || !flow::git::dirty(&folder).is_empty()) { if git_out(&folder, &["reset", "--hard", &head]).is_ok() { let _ = git_out(&folder, &["clean", "-fd"]); } }
    crate::limits::spent::count(id, "reviewer", 10000); // its tokens are the task's, read while the task still names its conversation
    // Its agent woken meanwhile, the task no longer names its reviewer: that one's tab goes all the same.
    let named = |o: &&Value| get(id).is_some_and(|c| c.at("link").at("reviewer").s("pane") == o.s("pane"));
    match opened.as_ref().filter(|o| !named(o)) { Some(o) => flow::tabs::close_reviewer_tab(&api, id, o), None => close_reviewer(id) }
    if get(id).map(|c| c.s("stage") == "reviewneeds").unwrap_or(false) { if let Err(e) = g.set(|t| { t.put("stage", "reviewing"); t.put("msg", "Review complete"); }) { if is_aborted(&e) { return Ok(given_up(id, &e.msg)); } } }
    if review.is_none() && cut.is_some() {
        if let Some(c) = &cut { crate::limits::quota_told::measure(id, &rkind, &c.error, now()); }
        // Not a review: the task's count of reviews is put back, so the next try has this number.
        if let Err(e) = g.set(|t| { if plan.is_none() && t.i("reviewRound") == round { t.put("reviewRound", round - 1); } }) { if is_aborted(&e) { return Ok(given_up(id, &e.msg)); } }
        return Ok(Reviewed { cut: true, error, auth, by, cut_by: cut, ..Default::default() });
    }
    let Some(mut rv) = review else { return Ok(Reviewed { error: if error.is_empty() { "no valid verdict".into() } else { error }, auth, by, ended, refused: turned_down, screen, ..Default::default() }) };
    if !qa { gate::stamp(&mut rv, ch.s("review.mustFix")); }
    if plan.is_none() { gate::count_reprises(&mut rv, &before); }
    rv.put("by", by.clone()); // who reviewed: the task's history keeps it
    if risk.is_some() { let e = start::effort_for(&rkind, &rmodel, &reffort); rv.put("effort", if e.is_empty() { "default".to_string() } else { e }); } // the effort it really ran at
    if plan.is_some() { let _ = std::fs::remove_dir_all(&dir); rv.del("listed"); return Ok(Reviewed { review: Some(rv), by, ..Default::default() }); }
    // Move the folder to the task's artifacts and publish the evidence page.
    let art = artifacts_dir(id);
    if let Ok(rd) = std::fs::read_dir(&art) { for e in rd.flatten() { let n = e.file_name().to_string_lossy().into_owned(); if n != crate::research::REPORT && n != crate::plan::PLAN { let _ = std::fs::remove_dir_all(e.path()); let _ = std::fs::remove_file(e.path()); } } }
    let _ = std::fs::create_dir_all(&art);
    crate::refusals::take_back(&t);
    let _ = crate::util::copy_dir(&dir, &art);
    let _ = std::fs::remove_dir_all(&dir);
    let t = get(id).unwrap_or(t);
    let ctx = json!({ "id": id, "round": review_round(&t), "title": t.at("title"), "description": t.at("description"), "summary": text, "stat": change.map(|c| c.at("stat").clone()), "head": change.map(|c| c.at("head").clone()), "pr": t.at("pr") });
    let listed = rv.at("listed").clone();
    let artifacts = crate::review_page::publish_review(ch.b("review.evidence"), &art, &listed, &Value::Object(rv.clone()), &t, &ctx).unwrap_or_default();
    rv.put("artifacts", artifacts);
    rv.del("listed");
    Ok(Reviewed { review: Some(rv), by, ..Default::default() })
}
