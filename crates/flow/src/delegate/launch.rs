//! Starting the agent's program: its name, the launch arguments that are the board's own (the turn-end hook with a
//! new secret token, the standing rules, a conversation id), waiting for it to be up, and the first text.
use super::rules::{first_prompt, rules_as};
use crate::agents::{adapter, installed, start, start_failed};
use crate::clock::now;
use crate::err::Res;
use crate::flow;
use crate::json::*;
use crate::plan;
use crate::runner::Guard;
use crate::store::files::dir_of;
use crate::store::inbox::{queue_text, take_words, untake_text};
use crate::store::marks::set_token;
use crate::store::repos::{cwd_of, folder_of};
use crate::store::settings::lookup::{setting_text, work};
use crate::store::settings::values::agent_of;
use crate::store::tasks::{get, Task};
use std::path::{Path, PathBuf};

/// `sw-` + the repo name (lower-case, anything outside [a-z0-9] as `-`, 16 characters) + `-<n>`. Always matches
/// herdr's [a-z][a-z0-9_-]{0,31}. The name is a convenience: every later command targets the stored pane id.
pub fn agent_name(t: &Obj, taken: &[String]) -> String {
    let repo: String = t.s("repo").to_lowercase().chars().map(|c| if c.is_ascii_lowercase() || c.is_ascii_digit() { c } else { '-' }).take(16).collect();
    let base = format!("sw-{repo}-{}", t.t("n"));
    if !taken.contains(&base) { return base; }
    let h = sha1_smol::Sha1::from(format!("{}:{}:{}", t.s("id"), t.s("root"), now())).digest().to_string();
    format!("{base}-{}", &h[..4])
}
pub struct Extras { pub hook: Vec<String>, pub rules: Vec<String>, pub hooked: bool, pub session: Option<String>, pub version: String }
/// The launch arguments that are the board's own: the turn-end hook (with a new secret token) and the standing rules.
/// Nothing is written to the user's own agent settings.
pub fn launch_extras(t: &Task, role: &str, kind: &str, round: i64, standing: &str, resume: Option<&str>) -> Res<Extras> {
    let token = crate::util::random_hex(18);
    set_token(t.s("id"), role, &token, round)?;
    let mut hook = None;
    if installed::hook_usable(kind) {
        let h = adapter::Hook { shim: flow::send::shim().display().to_string(), id: t.t("id"), role: role.into(), token, round, dir: dir_of(t.s("id")), trusted: super::trusted::trusted(t, role) };
        hook = adapter::hook_args(kind, &h).ok().flatten();
    }
    let session = if resume.is_none() { adapter::new_session(kind) } else { None };
    let rules = if !standing.is_empty() && adapter::has_standing(kind) { adapter::standing(kind, standing, &dir_of(t.s("id")))? } else { vec![] };
    Ok(Extras { hooked: hook.is_some(), hook: hook.unwrap_or_default(), rules, session, version: installed::version_of(kind) })
}
/// Used by a first delegation and by restarting an exited agent. The pane must be at its shell prompt.
pub fn start_agent(id: &str, g: &mut Guard, prompt: &str, resume: Option<&str>) -> Res<&'static str> { start_agent_as(id, g, prompt, resume, !prompt.is_empty()) }
/// The same; `settle`: wait until it has drawn its screen, also with no prompt (a text handed over just after: sleep/wake.rs).
pub fn start_agent_as(id: &str, g: &mut Guard, prompt: &str, resume: Option<&str>, settle: bool) -> Res<&'static str> {
    launch(id, g, prompt, resume, settle, false)
}

/// Make the agent available for a decision while the task still waits for an accepted answer.
pub(crate) fn resume_waiting(id: &str, session: &str) -> Res<()> {
    launch(id, &mut Guard::free(id), "", Some(session), true, true).map(|_| ())
}

fn launch(id: &str, g: &mut Guard, prompt: &str, resume: Option<&str>, settle: bool, keep_wait: bool) -> Res<&'static str> {
    let t = get(id).ok_or("the task is gone")?;
    let api = flow::task::h(&t);
    let kind = t.t("agent");
    // The worker's settings, read now, as it starts. A planner of its own runs on its own program and model.
    let w = work(Some(&t));
    let worker = start::role_of("worker", &|n| w.at(n).clone());
    let who = if plan::planner(&t) { let wr = t.at("plan").at("writer"); start::Role { kind: wr.t("kind"), model: wr.t("model"), effort: String::new(), fast: false, access: worker.access.clone(), instructions: worker.instructions.clone() } } else { worker.clone() };
    let took = agent_of(if plan::planner(&t) { "" } else { t.s("on") });
    let model = if took.kind == kind { took.model } else if who.kind == kind { who.model.clone() } else { String::new() };
    let level = start::effort_for(&kind, &model, &who.effort);
    let root = if t.b("root") { PathBuf::from(t.s("root")) } else { folder_of(t.s("id")) };
    let cwd = Some(t.s("worktree")).filter(|w| !w.is_empty() && Path::new(w).exists()).map(PathBuf::from).unwrap_or_else(|| root.clone()); // where it starts
    installed::pre_trust(&kind, &root, &cwd, &who.access);
    let taken: Vec<String> = api.agents().unwrap_or_default().iter().filter(|a| a.s("pane_id") != t.at("link").s("pane")).map(|a| a.t("name")).filter(|n| !n.is_empty()).collect();
    let name = agent_name(&t, &taken);
    if plan::planner(&t) { flow::tabs::name_tab(&api, t.at("link").s("tab"), flow::tabs::PLANNER_TAB); } else { flow::tabs::name_agent_tab(&api, t.at("link").s("tab"), Some(&t)); }
    let x = launch_extras(&t, "agent", &kind, 0, "", resume)?;
    let fast = if plan::planner(&t) { None } else { Some(who.fast) };
    let args = |hooked: bool| -> Res<Vec<String>> {
        let mut extra = if hooked { x.hook.clone() } else { vec![] };
        // Without its hooks it has no guards, so it is told what they would have refused.
        if adapter::has_standing(&kind) { extra.extend(adapter::standing(&kind, &rules_as(&t, hooked), &dir_of(t.s("id")))?); }
        start::start_args(&kind, &start::StartOpts { model: model.clone(), effort: level.clone(), fast, access: who.access.clone(), resume: resume.unwrap_or("").into(), session: x.session.clone().unwrap_or_default(), extra, folder: cwd.clone() })
    };
    let (mut blocked, mut hooked) = (false, x.hooked);
    let pane = t.at("link").t("pane");
    // Its temporary folder, as TMPDIR and the rest: removed with all in it when the task ends (temp.rs).
    let tmp = crate::temp::made(&t);
    let _ = api.pane_run(&pane, &crate::temp::export_line(&t));
    let mut used: Vec<String> = vec![]; // the arguments it was started on: built once a try (OpenCode 2 makes a conversation)
    let mut start_with = |with_hook: bool| -> Res<()> {
        used = args(with_hook)?;
        // In a read-only mount while its plan waits (plan/sandbox.rs).
        match plan::sandbox::start_program(&api, &t, &name, &kind, &pane, &used, "writer") {
            Ok(()) => Ok(()),
            Err(e) if e.code == "agent_not_ready" => { blocked = true; Ok(()) } // a dialog is in the way: the text waits in the inbox
            Err(e) => Err(e.into()),
        }
    };
    let mut started = start_with(hooked);
    // Once more without the hook arguments, from a clean shell prompt. Not where its shell was never at its prompt (tried
    // again already), nor where its line was typed (never a second program).
    if started.as_ref().is_err_and(|e| hooked && !e.msg.contains("canonical mode") && !e.msg.contains(crate::herdr::typed_start::TYPED)) {
        start_failed::tidy(&api, &pane, &start_failed::screen_of(&api, &pane));
        hooked = false; started = start_with(false);
    }
    if let Err(e) = started {
        // A conversation that ends as it is reopened never took its text either: counted as one (delegate/fresh.rs).
        if resume.is_none() || prompt.is_empty() || !start_failed::ended_at_start(&kind, &e.msg, &start_failed::screen_of(&api, &pane)) { return Err(e); }
        g.set(|t| { t.put("resumedFrom", resume.unwrap_or("")); t.put("unsent", Value::Null); })?;
        crate::submit::note_ended(id, prompt);
        return Ok("sent");
    }
    // herdr calls the program ready before it has drawn anything; text typed that early loses its enter (submit.rs).
    if settle && !blocked { let launch = std::iter::once(crate::agents::kinds::program(&kind).to_string()).chain(used).collect::<Vec<_>>().join(" "); crate::submit::settle(&api, &pane, &launch); }
    // The send time arms the pipeline: nothing older than this counts as the turn's end.
    let (session, version, boxed) = (resume.map(String::from).or(x.session.clone()), x.version.clone(), plan::sandbox::boxed(&t));
    // Words that came for it since its prompt was made (actions/starting.rs) are taken in the change that says it is up:
    // none can come between the two.
    let mut late: Vec<String> = vec![];
    let set = g.set(|t| {
        if !prompt.is_empty() { late = take_words(id).unwrap_or_default(); }
        if !keep_wait {
            if t.s("stage") != "done" { t.put("stage", "working"); } // a done one whose terminal you open is asked nothing
            crate::flow::ready::cancel(t); t.put("armedAt", now()); t.put("expectedWake", Value::Null); t.put("turnOpen", true); t.put("turnBy", "start"); t.put("msg", "");
        }
        t.obj_mut("link").put("agent", name.clone());
        if !(t.i("workAt") >= t.i("since") && t.has("workAt")) { t.put("workAt", now()); }
        t.put("startedAgentAt", now()); t.put("exitedAt", Value::Null); t.put("tmp", tmp.display().to_string());
        t.put("hooked", hooked); t.put("agentVersion", version.clone()); t.put("sent", Value::Null); t.put("unsent", Value::Null);
        if plan::open(t) { t.obj_mut("plan").put("mode", boxed); } // in the mount: started again after the yes (plan/build.rs)
        if t.at("failure").s("stage") == "send" { t.put("failure", Value::Null); }
        // The conversation it resumes, for a resume that ends before its text (delegate/fresh.rs); a new one is fresh.
        match resume { Some(r) => t.put("resumedFrom", r), None => { if !t.b("freshPending") { t.del("freshWaited"); } t.del("resumedFrom"); t.del("freshPending"); } }
        let s = session.clone().map(Value::String).unwrap_or(Value::Null);
        if s != *t.at("session") && !(s.is_null() && t.s("session").is_empty()) {
            t.put("session", s); t.put("transcript", Value::Null);
            let h = t.obj_mut("handled"); h.put("msg", Value::Null); h.put("pos", 0);
        }
    });
    let n = late.len();
    let back = || if n > 0 { untake_text(id, n) } else { Ok(()) };
    let t = match set { Ok(t) => t, Err(e) => { back()?; return Err(e); } };
    if prompt.is_empty() { return Ok("started"); }
    let prompt = &std::iter::once(prompt.to_string()).chain(late).collect::<Vec<_>>().join("\n\n");
    let mut extra = Obj::new();
    if resume.is_none() { extra.put("first", true); }
    if blocked { queue_text(id, prompt, extra)?; return Ok("queued"); }
    let r = flow::send::deliver(&t, prompt, None, resume.is_none());
    // Its program ended before anything was typed in: the same as one that ended with the text in its box.
    if r.is_err() && resume.is_some() && api.agent_get(&pane).is_ok_and(|a| a.is_none()) { crate::submit::note_ended(id, prompt); return Ok("sent"); }
    if r.is_err() { back()?; }
    r
}
/// Which program works on the task is `worker.agent` as it reads when the agent starts, not when it was queued. Only
/// a conversation that is reopened keeps its program, which is the one that holds it.
pub fn agent_now(g: &mut Guard, t: Task) -> Res<Task> {
    if (t.b("startedAgentAt") && resumable(&t)) || plan::planner(&t) { return Ok(t); }
    let k = agent_of(&if t.b("on") { t.t("on") } else { setting_text("worker.agent", Some(&t)) }).kind;
    if !k.is_empty() && k != t.s("agent") { return g.set(|t| { t.put("agent", k.clone()); t.put("app", k.clone()); t.put("session", Value::Null); t.put("transcript", Value::Null); }); }
    Ok(t)
}
/// It resumes the conversation whose id the board chose (or learned) at launch, when the program still has it. A
/// program whose files the board does not read is taken at its word: the id herdr's integration reported, or the one
/// the board gave it, which it saved once it was prompted.
pub fn resumable(t: &Task) -> bool {
    let k = t.s("agent");
    if !t.b("session") || adapter::resume_args(k, "x").is_empty() { return false; }
    if !crate::agents::kinds::kind(k).map(|a| a.reads_turn).unwrap_or(false) { return t.b("sent") || t.b("said"); }
    adapter::transcript(k, t.s("session"), &cwd_of(t)).is_some()
}
/// The prompt for an agent that is started again on a task it worked on before: (resume, prompt).
pub fn again_prompt(t: &Task, waiting: &[String]) -> (Option<String>, String) {
    if resumable(t) { return (Some(t.t("session")), flow::send::with_tail(t, &if waiting.is_empty() { "Continue where you left off.".into() } else { waiting.join("\n\n") })); }
    let said = if t.b("said") { format!("Your last message was:\n{}", t.s("said")) } else { String::new() };
    (None, [first_prompt(t), said, "You were working on this before and your session ended. Continue from the state of this branch.".into(), waiting.join("\n\n")].into_iter().filter(|s| !s.is_empty()).collect::<Vec<_>>().join("\n\n"))
}
/// Text the agent never started on goes in again, word for word, once its program has been started anew.
pub fn unsent_prompt(t: &Task, waiting: &[String]) -> (Option<String>, String) {
    let u = t.at("unsent");
    let mut all = vec![u.t("text")];
    all.extend(waiting.iter().cloned());
    if u.b("first") { return (None, all.join("\n\n")); }
    if resumable(t) { (Some(t.t("session")), all.join("\n\n")) } else { again_prompt(t, &all) }
}
pub fn exists(p: &str) -> bool { !p.is_empty() && Path::new(p).exists() }
