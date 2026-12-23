//! The pump: the detached job that starts a coordinator and types into it, one at a time per coordinator. Whoever
//! ticks (the keeper, or the board without one) starts a pump for anything left waiting: a message that met a dialog on
//! the Coordinator's screen is typed in once the dialog is gone.
use super::arrive::{self, Stand};
use super::ended;
use super::look::look as look_now;
use super::place::{close_place, move_over, nowhere, open_tab};
use super::requests::{kick, rest_ms, trimmed};
use super::co::Co;
use super::rules::rules_of;
use super::rules_place::{intro_line_of, put_rules};
use super::state::{change, dir_of, get, home, pumping};
use super::who::{choice_of, OFF_WORDS};
use crate::agents::{adapter, installed, start, start_failed};
use crate::clock::now;
use crate::err::Res;
use crate::herdr::cli::socket_exists;
use crate::herdr::Herdr;
use crate::json::*;
use crate::store::files::marker;
use crate::store::marks::due;
use crate::store::move_home::moved_from;
use crate::submit::{confirm, hand_late, settle, shown};
use std::collections::HashSet;
use std::path::Path;

use crate::status_words::COORDINATOR_UNSENT as UNSENT;
fn up(socket: &str) -> bool { crate::herdr::cli::fake().is_some() || socket_exists(socket) }
fn mine(c: &Obj) -> bool { c.at("pump").i("pid") == std::process::id() as i64 }
/// Another process pumps for it now.
pub fn pumped_by_other(c: &Obj) -> bool { pumping(c) && !mine(c) }
/// How a start went: its program is up, a dialog is in its way, or it ended at once (ended.rs says what is next).
#[derive(PartialEq)]
enum Up { Yes, Dialog, Ended }
pub(super) fn said_in(co: &Co, mark: &Value, text: &str) -> Option<bool> {
    let c = get(co)?;
    shown(c.at("run").s("kind"), c.so("transcript").map(Path::new), c.s("session"), &home(co), mark, text)
}
pub fn tick(co: impl Into<Co>) {
    let co = &co.into();
    let mut c = get(co);
    // Still in the space of its own from before it lived in a tab: moved over as it is, whatever it is doing.
    if let Some(x) = &c { if x.b("workspace") && up(&co.socket) && !pumping(x) && due(&co.mark("coordinator-move"), 60000) { let _ = move_over(&Herdr::new(Some(co.socket.clone())), co, true); c = get(co); } }
    if let Some(x) = &c { if x.b("typed") && x.b("pane") && up(&co.socket) && !(pumping(x) && !mine(x)) { arrive::look_typed(co, x); } }
    if let Some(x) = c.as_ref().filter(|_| up(&co.socket)) { arrive::tick(co, x); c = get(co); }
    let Some(c) = c else { return };
    // A turn that ended on a message held back (held.rs): the order to do it itself goes in.
    if c.b("run") && due(&co.mark("coordinator-held"), 3000) { let yes = super::rules_yes::on(); if yes || c.at("held").is_object() { super::held::tick(co, &c, super::held::last_turn(co, &c), yes); } }
    let c = if c.at("held").is_object() { get(co).unwrap_or(c) } else { c };
    if (c.arr("queue").is_empty() && !c.b("want")) || (pumping(&c) && !mine(&c)) || !up(&co.socket) { return; }
    if c.b("stopped") && !c.b("want") { return; } // stopped stays stopped, also with words still waiting
    if c.b("error") && !c.b("want") { return; } // a start that failed is not tried again by itself
    if due(&co.mark("coordinator"), 3000) { kick(co); }
}
/// The conversation it is in: the newest one saved in its folder since this Coordinator began; for a program whose
/// files the board does not read, the one herdr's integration names for its pane.
pub fn active(co: impl Into<Co>, c: &Obj) -> Option<String> {
    let co = &co.into();
    let Some(run) = c.o("run") else { return c.so("session").map(String::from) };
    let since = if c.b("since") { c.i("since") } else { c.i("startedAt") };
    let h = home(co);
    // A project coordinator shares its folder with the human's own chats in the repo: the newest one there may be theirs.
    // Only what herdr names for its own pane moves it to another conversation; else it keeps the one it has.
    let id = if co.repo().is_some() { told_session(co, c) } else { adapter::latest_session(run.s("kind"), &h, since, moved_from(&h).as_deref()).or_else(|| told_session(co, c)) };
    if let Some(i) = &id { if i != c.s("session") { let (since_v, i2) = (c.at("since").clone(), i.clone()); let _ = change(co, |x| { if *x.at("since") != since_v || x.s("session") == i2 { return false; } x.put("session", i2.clone()); true }); } }
    id.or_else(|| c.so("session").map(String::from))
}
/// The conversation herdr's integration names for the Coordinator's pane, if any.
fn told_session(co: &Co, c: &Obj) -> Option<String> {
    if !c.b("pane") || !up(&co.socket) { return None; }
    let a = Herdr::new(Some(co.socket.clone())).agent_get(c.s("pane")).ok().flatten()?;
    Some(a.at("agent_session").t("value")).filter(|s| !s.is_empty())
}
fn ensure(api: &Herdr, co: &Co) -> Res<Up> {
    let mut c = get(co).unwrap_or_default();
    if c.b("run") && !c.b("freshPending") { active(co, &c); c = get(co).unwrap_or_default(); }
    std::fs::create_dir_all(home(co))?;
    // Its standing rules are files in its folder, brought up to date before every message.
    let who = c.o("run").cloned().or_else(|| c.o("pick").cloned()).or_else(|| choice_of(co));
    let text = rules_of(co, &crate::flow::send::shim().display().to_string());
    if let Some(w) = &who { let _ = put_rules(co, w.s("kind"), &text); }
    let mut pane = if c.b("pane") { api.pane_get(c.s("pane")) } else { None };
    if c.b("workspace") { match move_over(api, co, false) { Ok(p) => pane = p, Err(_) => { close_place(api, &c); let _ = change(co, |c| { nowhere(c); true }); pane = None; } } }
    // A board kept somewhere else than the default is the board its commands must reach.
    let env: Vec<(String, String)> = ["HERDR_PROJECTS_HOME", "HERDR_PROJECTS_DATA_DIR", "HERDR_PROJECTS_CONFIG_DIR", "HERDR_PROJECTS_REPORTS_DIR"].iter().filter_map(|k| std::env::var(k).ok().filter(|v| !v.is_empty()).map(|v| (k.to_string(), v))).collect();
    let pane = match pane { Some(p) => p, None => open_tab(api, co, &env)? };
    c = get(co).unwrap_or_default();
    if api.agent_get(pane.s("pane_id"))?.is_some() { return Ok(Up::Yes); }
    // Its program is not running: start it. The same conversation when there was one and the program can reopen it.
    let run = match c.o("run").cloned().or_else(|| c.o("pick").cloned().map(|mut p| { p.put("oneOff", true); p })).or_else(|| choice_of(co)) { Some(r) => r, None => crate::fail!("{OFF_WORDS}") };
    let k = run.t("kind");
    if !installed::installed(&k) { crate::fail!("\"{k}\" is not installed here, so it cannot be the {}.", co.name()); }
    let saved = !crate::agents::kinds::kind(&k).map(|a| a.reads_turn).unwrap_or(false) || adapter::transcript(&k, c.s("session"), &home(co)).is_some();
    let resume = if c.b("run") && c.b("session") && !c.b("freshPending") && !adapter::resume_args(&k, "x").is_empty() && saved { Some(c.t("session")) } else { None };
    let session = if resume.is_none() { adapter::new_session(&k) } else { None };
    // The rules ride on no launch flag: the program reads them from its folder, so they are told once.
    let (reads, mut launch) = put_rules(co, &k, &text)?;
    // The guard on its last message under approve.coordinator yes (ask_guard.rs): a Stop hook, read at every turn end.
    launch.extend(super::ask_guard::launch_args(&k, &dir_of(co))?);
    if co.is_top() { let _ = std::fs::remove_file(dir_of(co).join("rules.md")); }
    installed::pre_trust(&k, &home(co), &home(co), if run.b("access") { run.s("access") } else { "full" });
    let taken: Vec<String> = api.agents()?.iter().filter(|x| x.s("pane_id") != pane.s("pane_id")).map(|x| x.t("name")).collect();
    let mut name = co.agent_name();
    let mut n = 2;
    while taken.contains(&name) { name = format!("{}-{n}", co.agent_name()); n += 1; }
    let began = now();
    change(co, |c| { c.put("starting", began); true })?;
    let args = start::start_args(&k, &start::StartOpts { model: run.t("model"), effort: run.t("effort"), access: if run.b("access") { run.t("access") } else { "full".into() }, fast: run.b("fast").then_some(true), resume: resume.clone().unwrap_or_default(), session: session.clone().unwrap_or_default(), extra: launch, folder: home(co), ..Default::default() })?;
    let mut blocked = false;
    match api.agent_start(&name, &k, pane.s("pane_id"), &args, 60000) {
        Ok(_) => { settle(api, pane.s("pane_id"), &std::iter::once(crate::agents::kinds::program(&k).to_string()).chain(args).collect::<Vec<_>>().join(" ")); }
        Err(e) if e.code == "agent_not_ready" => blocked = true, // a dialog is in the way: what you said waits
        Err(e) => {
            // It ended as it reopened its conversation: tried again, then in a new one (ended.rs).
            let screen = start_failed::screen_of(api, pane.s("pane_id"));
            if resume.is_some() && start_failed::ended_at_start(&k, &e.message, &screen) {
                if let Some(c) = get(co) { close_place(api, &c); }
                change(co, |c| { nowhere(c); c.put("starting", 0); true })?;
                ended::at_start(co, &screen)?;
                return Ok(Up::Ended);
            }
            ended::restore(co);
            // Why, in plain words, read from its terminal before its tab is closed; the whole account goes in its log.
            let why = start_failed::say(api, &start_failed::Start { kind: &k, setting: "coordinator.agent", again: "send your message again" }, pane.s("pane_id"), &e.message, &dir_of(co).join("start.log"));
            if let Some(c) = get(co) { close_place(api, &c); }
            let _ = change(co, |c| { nowhere(c); c.put("starting", 0); true });
            crate::fail!("{why}");
        }
    }
    let version = installed::version_of(&k);
    change(co, |c| {
        c.put("startedAs", if resume.is_some() { "resume" } else { "new" }); c.del("freshPending"); // for one that ends before it reads (ended.rs)
        c.put("run", run.clone()); c.put("pick", Value::Null); c.put("agent", name.clone()); c.put("startedAt", now()); c.put("version", version.clone()); c.put("starting", 0); c.put("rulesHash", super::rules_news::hash(&text));
        c.put("intro", !reads && resume.is_none()); // a program not known to read a rules file: one line before the first message points at it
        c.put("brief", true); // its repo's brief goes with the first message typed in, however long that waits (brief.rs)
        if resume.is_none() { c.put("session", session.clone().map(Value::String).unwrap_or(Value::Null)); c.put("transcript", Value::Null); c.put("since", began); c.put("seen", Value::Null); }
        true
    })?;
    Ok(if blocked { Up::Dialog } else { Up::Yes })
}
pub fn pump(co: impl Into<Co>) {
    let co = &co.into();
    let mut took = false;
    let _ = change(co, |c| { if pumping(c) && !mine(c) { return false; } took = true; c.put("pump", marker()); true });
    if !took { return; }
    let mut taken: HashSet<String> = HashSet::new(); // the requests this pump took up
    let r = run_pump(co, &mut taken);
    // Only the error is written down. A request made meanwhile is still there for the next pump, and so are your words.
    if let Err(e) = r { let _ = change(co, |c| { c.put("error", ended::kept(&e.msg)); true }); }
    let mut more = false;
    let _ = change(co, |c| { if !mine(c) { return false; } c.put("pump", Value::Null); c.put("starting", 0); more = c.b("want") && !taken.contains(&c.at("want").t("at")); true });
    if more { kick(co); } // asked for while this one ran
}
/// The board's own words, no words of yours: a wake, news, a message of its own. They keep their first words.
fn of_board(m: &Value) -> bool { ["autopilot", "news", "approval", "escalation", "fresh"].iter().any(|k| m.b(k)) }
fn run_pump(co: &Co, taken: &mut HashSet<String>) -> Res<()> {
    let api = Herdr::new(Some(co.socket.clone()));
    for _ in 0..50 {
        let mut c = get(co).unwrap_or_default();
        if let Some(w) = c.o("want").cloned() {
            taken.insert(w.t("at"));
            // Its conversation is known before its terminal goes: a restart reopens it.
            if w.s("what") != "open" { if c.b("run") { active(co, &c); c = get(co).unwrap_or(c); } arrive::look(co, &api); close_place(&api, &c); arrive::back(co); }
            let _ = change(co, |c| {
                if c.at("want").at("at") == w.at("at") { c.put("want", Value::Null); }
                if w.s("what") == "open" { return true; }
                nowhere(c);
                if w.s("what") == "new" { for (k, v) in obj(json!({ "run": null, "pick": w.at("pick"), "session": null, "transcript": null, "seen": null, "freshPending": null, "freshStart": null, "intro": false, "last": "", "where": [], "mark": null })) { c.insert(k, v); } }
                true
            })?;
            // Stopped is stopped: words that were still waiting stay waiting. Only something said after the stop starts it again.
            if w.s("what") == "stop" {
                let at = w.i("at");
                // The board's own order to a held message (held.rs) is no word of the human's: it goes with the stop.
                c = change(co, |c| { let q: Vec<Value> = c.arr("queue").iter().filter(|m| !m.b("held")).cloned().collect(); let s = !c.b("want") && !q.iter().any(|m| m.i("at") > at); c.put("queue", q); c.put("stopped", s); true })?;
                if c.b("stopped") { break; }
                continue;
            }
        } else if c.arr("queue").is_empty() || c.b("stopped") { break; }
        let run_was = get(co).map(|c| c.i("startedAt")).unwrap_or(0);
        let how = ensure(&api, co)?;
        if how == Up::Ended { continue; }
        let started = get(co).map(|c| c.i("startedAt")).unwrap_or(0) != run_was; // a wake that started it: its run counts as at rest
        if how == Up::Dialog { break; } // the tick tries again
        if get(co).map(|c| c.b("error")).unwrap_or(false) { change(co, |c| { c.put("error", ""); true })?; }
        c = get(co).unwrap_or_default();
        let (mut stuck, mut over_early) = (false, false);
        for m in c.arr("queue").to_vec() {
            // Asked to stop (or restart, or begin anew) while an earlier message went in: that comes first.
            if get(co).map(|c| c.b("want")).unwrap_or(false) { break; }
            if m.b("autopilot") && crate::autopilot::record::words(co, "coordinator.access") == "ask" { continue; } // it would wait at a permission prompt: the tick takes it back
            let ag = api.agent_get(c.s("pane")).ok().flatten();
            let run = get(co).map(|c| c.i("startedAt")).unwrap_or(0);
            let seq = ag.as_ref().map(|a| a.at("completion_seq").clone()).unwrap_or(Value::Null);
            let at_rest = ag.as_ref().map(|a| ["idle", "done"].contains(&a.s("agent_status"))).unwrap_or(false);
            // Has this run of the program finished a turn since the last words went in, and is it at rest? Then
            // whatever went in a while ago has been dealt with.
            if at_rest && !seq.is_null() {
                change(co, |c| {
                    if !c.at("mark").is_object() || c.at("mark").i("run") != run || *c.at("mark").at("seq") == seq { return false; }
                    let mut list = c.arr("where").to_vec();
                    let due: Vec<usize> = (0..list.len()).filter(|i| !list[*i].b("handled") && list[*i].b("sentAt") && now() - list[*i].i("sentAt") >= rest_ms()).collect();
                    if due.is_empty() { return false; }
                    for i in due { if let Some(o) = list[i].as_object_mut() { o.put("handled", true); } }
                    c.put("where", list);
                    true
                })?;
            }
            let id = if m.b("id") { m.t("id") } else { m.t("at") };
            let same = |x: &Value| if m.b("id") { x.s("id") == m.s("id") } else { x.at("at") == m.at("at") && x.at("text") == m.at("text") };
            let note = m.at("where").is_object().then(|| { let mut n = m.o("where").cloned().unwrap_or_default(); n.put("said", m.at("said").clone()); n.put("at", m.at("at").clone()); n.put("id", id.clone()); n });
            let unsay = || if note.is_some() { let _ = change(co, |c| { let l: Vec<Value> = c.arr("where").iter().filter(|x| x.s("id") != id).cloned().collect(); c.put("where", l); true }); };
            if let Some(n) = &note { change(co, |c| { let mut l: Vec<Value> = c.arr("where").iter().filter(|x| x.s("id") != id).cloned().collect(); l.push(Value::Object(n.clone())); c.put("where", l); true })?; }
            // What it had last said when these words went in: the board shows them in its place until it says something new.
            let now_look = look_now(co);
            let (over, over_id) = (now_look.said.clone(), now_look.turn.as_ref().filter(|t| t.finished).map(|t| t.id.clone()).unwrap_or_default());
            let release = || { let _ = change(co, |c| {
                let mut q = c.arr("queue").to_vec();
                for x in q.iter_mut().filter(|x| same(x)) { if let Some(o) = x.as_object_mut() { o.del("handing"); } }
                c.put("queue", q);
                if m.b("autopilot") { crate::autopilot::wake::settle_off(co, c); }
                true
            }); };
            let intro = get(co).map(|c| c.b("intro")).unwrap_or(false);
            let (news, rules_hash) = super::rules_news::before_next(co, &get(co).unwrap_or_default(), m.b("autopilot"));
            let head = if intro { Some(intro_line_of(co)) } else { news };
            // A project coordinator is given its repo's brief with what goes in first after a start, and with each wake.
            let head = if get(co).map(|c| c.b("brief")).unwrap_or(false) || m.b("autopilot") { super::brief::with_brief(co, head) } else { head };
            let (mut held, mut words_in) = (None, String::new());
            // Its words are fixed right before herdr is given them, as its tasks stand then (announce.rs); it is this pump's
            // until herdr answered. Taken back meanwhile, or nothing left to say: not given.
            let r = hand_late(&api, c.s("pane"), || {
                let _ = change(co, |c| {
                    let settled = m.b("autopilot") && crate::autopilot::wake::settle_off(co, c);
                    let mut q = c.arr("queue").to_vec();
                    if let Some(i) = q.iter().position(|x| same(x)) {
                        let Some(mut x) = super::announce::compose(c, &q[i], started) else { return true };
                        x["handing"] = Value::Object(marker());
                        q[i] = x.clone();
                        c.put("queue", q);
                        held = Some(x);
                    }
                    settled || held.is_some()
                });
                let words = held.as_ref().map(|m| super::rules_news::with_head(head, m.s("text"), of_board(m))); // the board's news keeps its first words too
                words_in = words.clone().unwrap_or_default();
                words
            });
            let (typed, sure) = match r {
                Ok(Some(t)) => t,
                Ok(None) => { unsay(); continue }
                Err(e) if e.code == "agent_blocked" || e.code == "agent_not_ready" => { release(); unsay(); stuck = true; break; }
                // It ended before anything was typed in.
                Err(_) if api.agent_get(c.s("pane")).is_ok_and(|a| a.is_none()) => { release(); unsay(); over_early = true; break; }
                Err(e) => { release(); unsay(); return Err(e.into()); }
            };
            let Some(m) = held else { continue };
            change(co, |c| {
                let q: Vec<Value> = c.arr("queue").iter().filter(|x| !same(x)).cloned().collect(); c.put("queue", q);
                let reasons = if m.b("autopilot") && c.at("autopilot").at("wake").s("id") == m.s("id") { c.at("autopilot").at("wake").arr("reasons").to_vec() } else { vec![] };
                let mut l = c.arr("where").to_vec();
                for x in l.iter_mut() { if x.s("id") == id { if let Some(o) = x.as_object_mut() { o.put("sentAt", now()); } } }
                c.put("where", trimmed(&l));
                c.put("mark", json!({ "run": run, "seq": seq, "rest": at_rest }));
                c.put("intro", false); c.put("brief", false); c.put("rulesHash", rules_hash.clone()); c.put("sentAt", now());
                if !of_board(&m) { c.put("last", m.at("said").clone()); c.put("over", over.clone()); c.put("overId", over_id.clone()); } // a wake, or the board's news, is no words of yours
                crate::silent::coordinator::typed(c, &m, run, &seq, at_rest);
                // Who its turn is on: a task's agent that sent it (coordinator tell), and an autopilot wake (autopilot/).
                c.put("typedFrom", m.at("sender").clone()); c.put("typedId", id.clone());
                if m.b("autopilot") { crate::autopilot::wake::typed(c, &m, started); }
                // herdr did not say that it took it: said again, twice rather than not at all.
                if !sure { super::announce::give_back(co, c, m.arr("items"), &reasons); }
                // Not `sent` before it is known to have arrived (arrive.rs); events handed back just now are told again anyway.
                if sure || !(m.b("autopilot") || m.b("news")) { arrive::typed(c, &m, &words_in, typed.as_ref()); }
                true
            })?;
            // Typed is not sent: if it still sits at its prompt, enter is pressed again (never the words).
            let busy = typed.as_ref().map(|t| t.b("busy")).unwrap_or(false);
            let words = if busy { [get(co).map(|c| c.at("typed").t("text")).unwrap_or_default(), m.t("text")].into_iter().filter(|s| !s.is_empty()).collect::<Vec<_>>().join("\n\n") } else { m.t("text") };
            change(co, |c| { c.put("typed", if busy { let mut t = typed.as_ref().and_then(|t| t.as_object().cloned()).unwrap_or_default(); t.put("text", words.clone()); Value::Object(t) } else { Value::Null }); true })?;
            let mark = typed.clone().unwrap_or(Value::Null);
            if !confirm(&api, c.s("pane"), typed, Some(&|| said_in(co, &mark, &words))) { crate::fail!("{UNSENT}"); }
            if arrive::settled(co, &api, busy) == Stand::Ended { over_early = true; break; }
        }
        if over_early { ended::after(co, &api)?; continue; }
        if stuck { break; }
    }
    Ok(())
}
