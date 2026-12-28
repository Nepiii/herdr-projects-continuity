//! Adding and editing a task: add, rename, describe, pin, and a report of where it stands.
use super::shared::is_agent_stage;
use super::talk::stop;
use crate::err::Res;
use crate::flow;
use crate::json::*;
use crate::research::RESEARCH;
use crate::runner::{runner_alive, spawn_runner};
use crate::store::done_stays::refused;
use crate::store::failures::failure_patch;
use crate::store::repos::folder_for;
use crate::store::settings::{change::set_many, lookup::Scope};
use crate::store::tasks::{assert_unarchived, create, find, get, minutes, one_line, remove, update, Change, Task};
use crate::store::titles::titled;
use std::path::Path;

#[derive(Default)]
pub struct AddOpts { pub description: String, pub repo: String, pub research: Option<bool>, pub settings: Vec<(String, Value)>, pub from: String, pub plan: String, pub proposition: bool, pub carried: Obj }
/// `settings`: work settings of the task's own, from the start. `research`: the short form of research.only. `from`:
/// the task whose agent adds it: a task an automation made hands that on, so the new task never fires it. `plan`, `proposition`: task_plan.rs. `carried`: another machine's settings for it.
pub fn add(folder: &Path, title: &str, o: AddOpts) -> Res<Task> {
    let mut own = o.settings.clone();
    if let Some(r) = o.research { own.push((RESEARCH.into(), json!(r))); }
    let at = folder_for(&o.repo, folder)?;
    // A refused plan adds nothing, and no task is ever there for another to wait for.
    let plan = if o.plan.is_empty() { Value::Null } else {
        let (name, _) = crate::store::repos::repo_of(&at)?;
        let own: Obj = own.iter().cloned().collect();
        crate::task_plan::given(&obj(json!({ "id": format!("{name}/0"), "repo": name, "settings": own, "carried": { "settings": o.carried } })), &o.plan)?
    };
    let t = create(&at, title, &o.description, None)?;
    // A refused setting adds nothing: the task is taken away again.
    if !own.is_empty() { if let Err(e) = set_many(&own, &Scope::task(&t)) { remove(t.s("id")); return Err(e); } }
    if plan.is_object() || o.proposition { update(t.s("id"), |t| { crate::task_plan::mark(t, plan, o.proposition); Ok(Change::Write) })?; }
    if let Some(a) = crate::automations::told::inherited(&o.from) { update(t.s("id"), |t| { t.put("automation", a); Ok(Change::Write) })?; }
    get(t.s("id")).ok_or_else(|| "the task is gone".into())
}
/// A new title follows the same limit as a first one: too long, it is shortened and its full text opens the description.
fn retitle(t: &mut Task, title: &str) {
    let now = titled(title, t.s("description"));
    if !now.title.is_empty() { t.put("title", now.title); t.put("description", now.description); t.del("subject"); }
}
pub fn rename(id: &str, title: &str) -> Res<Task> { let cur = find(id)?; update(cur.s("id"), |t| { assert_unarchived(t)?; retitle(t, title); Ok(Change::Write) }) }
pub fn describe(id: &str, text: &str) -> Res<Task> { let cur = find(id)?; update(cur.s("id"), |t| { assert_unarchived(t)?; t.put("description", text.replace('\r', "").trim()); Ok(Change::Write) }) }
/// Keep a message attached to its task even when there is no agent or coordinator to deliver it to.
pub fn append_message(id: &str, text: &str, quote: bool) -> Res<Task> {
    let cur = find(id)?;
    let text = text.replace('\r', "");
    let message = if quote { super::talk::jean_message(text.trim()) } else { text.trim().to_string() };
    update(cur.s("id"), |t| {
        assert_unarchived(t)?;
        let description = [t.s("description"), &message].into_iter().filter(|s| !s.is_empty()).collect::<Vec<_>>().join("\n\n");
        t.put("description", description);
        Ok(Change::Write)
    })
}
pub fn pin(id: &str) -> Res<Task> { let cur = find(id)?; update(cur.s("id"), |t| { assert_unarchived(t)?; let p = !t.b("pinned"); t.put("pinned", p); Ok(Change::Write) }) }
/// Pinned (`on`) or not, whatever it was.
pub fn set_pin(id: &str, on: bool) -> Res<Task> { let cur = find(id)?; update(cur.s("id"), |t| { assert_unarchived(t)?; t.put("pinned", on); Ok(Change::Write) }) }

#[derive(Default)]
pub struct Report { pub state: String, pub question: Option<super::blocked::Question>, pub kind: String, pub motif: Option<String>, pub msg: String, pub suggest: String, pub title: String, pub progress: Option<Value>, pub eta: Option<Value>, pub own: &'static str }
fn clamp_pct(p: &Value) -> i64 { (number(p).round() as i64).clamp(0, 100) }
/// A report: the human (or any agent) says where a task stands. `own`: run from the task's own pane, "agent" or
/// "reviewer" ("" for anyone else). Its own agent says only that it is finished (`ready`), blocked, or that its work
/// ends with nothing to do (`dropped`, actions/dropped.rs), and the last of those wins; the finish line marks its work
/// done, so its own done, error or idle is refused (HP-133).
pub fn report(id: &str, r: Report) -> Res<Task> {
    report_with_answer(id, r).map(|(task, _)| task)
}

/// A blocked report can return an immediate answer to the agent that filed it.
pub fn report_with_answer(id: &str, r: Report) -> Res<(Task, Option<String>)> {
    let mut answer = None;
    let task = report_inner(id, r, &mut answer)?;
    Ok((task, answer))
}

fn report_inner(id: &str, r: Report, answer: &mut Option<String>) -> Res<Task> {
    let cur = find(id)?;
    if r.motif.is_some() || r.question.is_none() {
        super::motifs::refuse(Some(&cur), &r.state, r.motif.as_deref())?;
    }
    if !r.own.is_empty() && ["done", "error", "idle"].contains(&r.state.as_str()) {
        if r.own == "reviewer" { crate::fail!("{} is the task you review, so you cannot mark it {}. Your review finishes when you end your turn; the board then decides from your findings and merges the work.", cur.s("id"), r.state); }
        crate::fail!("{} is your own task, so you cannot mark it {}. When your work is finished, run report {} --state ready and stop; the board then checks, reviews and merges it. To wait for the human instead, report it blocked; when it ends with nothing for a human to do, report it dropped.", cur.s("id"), r.state, cur.s("id"));
    }
    if r.state == "done" && flow::task::is_agent_task(&cur) { super::closing::may_end(cur.s("id"), "marked done")?; } // an agent's task: the human's or a coordinator's (closing.rs)
    if !r.state.is_empty() { crate::limits::budget::held(&cur)?; }
    super::dropped::refuse_after(&cur, &r)?;
    if !r.title.is_empty() && r.state.is_empty() { return rename(cur.s("id"), &r.title); }
    if !["idle", "working", "blocked", "ready", "dropped", "done", "error"].contains(&r.state.as_str()) { crate::fail!("state must be one of: idle, working, blocked, ready, dropped, done, error"); }
    if r.state == "ready" { return ready(&cur, &r); }
    if r.state == "dropped" { return super::dropped::dropped(&cur, &r); }
    if r.state == "working" && r.own == "agent" && r.eta.is_some() { return crate::eta::report(&cur, &r); }
    // "Mark it idle" on a task whose agent is working means "stop it".
    if r.state == "idle" && flow::task::is_agent_task(&cur) && is_agent_stage(cur.s("stage")) { return stop(cur.s("id")).map(|s| s.task); }
    let delegated = flow::task::is_agent_task(&cur) && (is_agent_stage(cur.s("stage")) || ["asks", "nosummary", "approval", "reviewneeds", "failed", "plan"].contains(&cur.s("stage")));
    let mark = if r.state == "done" { flow::spaces::tidy_mark(&cur, "merged", "") } else { None };
    let t = update(cur.s("id"), |t| {
        assert_unarchived(t)?;
        if !r.title.is_empty() { retitle(t, &r.title); }
        if r.state == "blocked" {
            if super::recommendation::answer(t, &r)? {
                *answer = Some(r.suggest.clone());
                return Ok(Change::Write);
            }
            t.put("stage", "asks");
            t.put("kind", super::motifs::kind_of(&r));
            let at = crate::clock::now();
            let version = if r.own == "agent" || r.question.is_some() { flow::ready::next_report(t) } else { 0 };
            let m = one_line(&r.msg, 2048);
            let fallback = r.question.as_ref().map_or("Needs you", |q| q.text());
            t.put("msg", if m.is_empty() { fallback.to_string() } else { m });
            t.del("answeredQuestion");
            let question = r.question.as_ref().map_or_else(
                || json!({ "text": r.msg.trim(), "msg": t.at("msg"), "motif": r.motif }),
                |q| q.saved(&r, t.at("msg"), at, version),
            );
            t.put("question", question);
            // The answer its agent recommends, which ctrl+y sends (board/update/suggest.rs): for this wait only, the one
            // with these words; none with this report, none kept.
            let sug = r.suggest.trim();
            t.put("suggest", if sug.is_empty() { Value::Null } else { json!({ "text": sug, "msg": t.at("msg") }) });
            t.put("turnOpen", false);
            // The end of the turn it says this in is not a finish (finish/waiting.rs).
            if r.own == "agent" { t.put("selfBlocked", at); t.put("blocked", json!({ "at": at, "n": version, "kind": t.at("kind"), "motif": r.motif, "msg": t.at("msg"), "suggest": t.at("suggest") })); t.put("ready", Value::Null); }
            return Ok(Change::Write);
        }
        if delegated && runner_alive(t) { crate::fail!("{} is in the middle of a workflow step. Stop it first.", t.s("id")); }
        t.del("kind"); t.del("suggest"); t.del("question");
        t.put("msg", one_line(&r.msg, 2048));
        if r.state != "error" { t.put("failure", Value::Null); }
        let agent = flow::task::is_agent_task(t);
        match r.state.as_str() {
            "idle" => { t.put("stage", if agent { "stopped" } else { "todo" }); if !agent { t.put("app", Value::Null); } }
            "working" => {
                if agent { crate::fail!("{} has an agent. Reply to it, or delegate it again, to make it work.", t.s("id")); }
                t.put("stage", "progress"); let owner = t.at("owner").clone(); t.put("app", owner); t.put("since", crate::clock::now());
                if r.progress.is_some() || r.eta.is_some() { // one given alone keeps the other
                    let p = r.progress.as_ref().map(|p| json!(clamp_pct(p))).unwrap_or_else(|| t.at("watch").at("progress").clone());
                    let e = r.eta.as_ref().map(|e| minutes(e).map(|m| json!(m)).unwrap_or(Value::Null)).unwrap_or_else(|| t.at("watch").at("eta").clone());
                    t.put("watch", json!({ "progress": p, "eta": e }));
                }
            }
            "done" => { t.put("stage", "done"); t.put("mergeIntent", Value::Null); t.put("tidy", if agent { mark.clone().unwrap_or(Value::Null) } else { Value::Null }); }
            _ => { t.put("stage", "failed"); let d = one_line(&r.msg, 2048); for (k, v) in failure_patch(&obj(json!({ "stage": "agent", "title": "Marked as failed", "detail": if d.is_empty() { "No details given.".into() } else { d }, "auth": false }))) { t.insert(k, v); } }
        }
        Ok(Change::Write)
    })?;
    // Called done by you: its space leaves herdr's sidebar as after a merge. Unmerged work stays on its branch.
    if r.state == "done" && flow::task::is_agent_task(&t) { flow::sidebar::tell_sidebar(&t); spawn_runner("cleanup", t.s("id"), &["--merged"]); }
    Ok(t)
}
/// Its own agent says its work is finished (flow/ready.rs). It replaces a `blocked` it gave before: the task works
/// again, and the finish line starts once herdr shows the agent at rest. A finish line already under way for an older
/// report stops (runner.rs: Guard), and the newer one is finished at the next rest.
fn ready(cur: &Task, r: &Report) -> Res<Task> {
    if r.own != "agent" {
        if r.own == "reviewer" { crate::fail!("{} is the task you review: your review finishes when you end your turn.", cur.s("id")); }
        crate::fail!("ready is how a task's own agent says its work is finished. To finish {} with its work as it is, run: herdr-projects finish {}", cur.s("id"), cur.s("id"));
    }
    if cur.s("stage") == "done" { return Err(refused(cur.s("id"), format!("{} is done already: its work was checked and merged. Say in your last message what is left.", cur.s("id")))); }
    let _actor = crate::store::measures::requests::by(crate::store::measures::requests::By::Agent);
    let mut why = None;
    // Refused, the report it gave before no longer stands either: its stop would finish the work with that file in it.
    if let Err(e) = super::committed_report::refuse(cur) { update(cur.s("id"), |t| { super::choices::withdraw(t); Ok(Change::Write) })?; return Err(e); }
    let t = update(cur.s("id"), |t| {
        assert_unarchived(t)?;
        if let Err(e) = super::choices::check(t) { why = Some(e); super::choices::withdraw(t); return Ok(Change::Write); }
        let n = flow::ready::next_report(t);
        t.del("etaWake");
        let comp = if t.at("last").has("comp") { t.at("last").at("comp").clone() } else { t.at("handled").at("comp").clone() };
        t.put("ready", json!({ "n": n, "at": crate::clock::now(), "msg": one_line(&r.msg, 2048), "text": r.msg.trim(), "comp": comp }));
        for k in ["selfBlocked", "blocked", "suggest", "question"] { t.put(k, Value::Null); }
        // A chat while its review goes on (flow/chat.rs) is no new finish: the review's end decides.
        if crate::flow::chat::during(t) && ["reviewing", "reviewneeds"].contains(&t.s("stage")) { return Ok(Change::Write); }
        if !["working", "stopped", "todo", "progress", "queued", "starting", "setup"].contains(&t.s("stage")) { t.put("stage", "working"); t.put("msg", ""); t.del("kind"); t.put("turnOpen", true); }
        Ok(Change::Write)
    })?;
    if let Some(e) = why { return Err(e); }
    // Its stop in this turn was already handled, with no report (turn_ended.rs: `restAt`): nothing else would start the
    // finish line, so this does.
    if t.s("stage") == "working" && flow::ready::stop_seen(&t) && ["idle", "done", "unknown"].contains(&t.at("last").s("status")) { crate::runner::spawn_claimed("finish", t.s("id"), &[]); }
    Ok(t)
}
/// The human's own tasks: "I am on it".
pub fn start_human(id: &str) -> Res<Task> { report(id, Report { state: "working".into(), ..Default::default() }) }
