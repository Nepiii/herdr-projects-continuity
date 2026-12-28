//! The open solicitation on a task and its asked/answered lines, kept under that task's lock.
use crate::clock::{iso, now};
use crate::json::*;
use crate::store::{failures::usage_error, motifs::family, retries::waiting_of};
use crate::store::tasks::silent_coordinator_wait;
use std::cell::Cell;

#[derive(Clone, Copy, Default)]
pub enum By { Jean, Coordinator, Agent, AutoRecommendation, #[default] Stale }
impl By {
    fn word(self) -> &'static str {
        match self { Self::Jean => "jean", Self::Coordinator => "coordinator", Self::Agent => "agent", Self::AutoRecommendation => "auto-recommandation", Self::Stale => "stale" }
    }
}
thread_local! { static ACTOR: Cell<By> = const { Cell::new(By::Stale) }; }
pub struct Said(By);
impl Drop for Said { fn drop(&mut self) { ACTOR.with(|actor| actor.set(self.0)); } }
pub fn by(who: By) -> Said { Said(ACTOR.with(|actor| actor.replace(who))) }

fn detail(kind: &str, motif: &str, question: &str) -> Value {
    let question: String = question.split_whitespace().collect::<Vec<_>>().join(" ").chars().take(200).collect();
    json!({ "kind": kind, "motif": motif, "family": family(motif).unwrap_or(""), "question": question })
}

/// Once the last request field is gone, keep the task's measures only if they still hold something.
fn remove(t: &mut Obj, field: &str) {
    if let Some(measured) = t.get_mut("measured").and_then(Value::as_object_mut) {
        if measured.shift_remove(field).is_some() && measured.is_empty() { t.del("measured"); }
    }
}

/// The native pane and other live-only states are measured from the same reading as the board.
pub fn live(t: &mut Obj, wait: Option<(&str, &str)>) -> bool {
    if t.at("measured").at("liveRequest").is_object() == wait.is_some() { return false; }
    if let Some((kind, words)) = wait { t.obj_mut("measured").put("liveRequest", detail(kind, "", words)); }
    else { remove(t, "liveRequest"); }
    true
}

fn current(t: &Obj) -> Option<Value> {
    if t.b("archivedAt") || t.b("dropped") || waiting_of(t).is_some() { return None; }
    if let Some((kind, words)) = silent_coordinator_wait(t) {
        let own = t.s("stage") == "asks" && !["other", crate::chat_rest::KIND].contains(&t.s("kind"));
        let motif = if own { t.at("question").so("motif").unwrap_or_else(|| t.at("blocked").s("motif")) } else { "" };
        return Some(detail(kind, motif, &words));
    }
    if usage_error(t).is_some() { return None; }
    let kind = match t.s("stage") {
        "asks" if t.s("kind") == "other" || crate::chat_rest::at_rest(t) => return None,
        "asks" if t.b("kind") => t.s("kind"),
        "approval" | "plan" | "pick" => "permission",
        "failed" if t.at("failure").b("auth") => "auth",
        "failed" | "nosummary" => "error",
        "asks" | "reviewneeds" => "question",
        "after" if t.b("afterBlocked") => "question",
        "stopped" if t.b("limitStop") => "question",
        _ => return t.at("measured").at("liveRequest").as_object().map(|o| Value::Object(o.clone())),
    };
    let blocked = t.at("blocked");
    let question = t.at("question");
    let motif = if ["limite-budget", "limite-revue"].contains(&blocked.s("motif")) { blocked.s("motif") }
        else if t.s("stage") == "asks" && question.b("motif") && question.s("msg") == t.s("msg") { question.s("motif") }
        else if t.s("stage") == "asks" { blocked.s("motif") }
        else { "" };
    let words = if t.s("stage") == "asks" && question.b("text") && question.s("msg") == t.s("msg") { question.s("text") }
        else if !t.s("msg").is_empty() { t.s("msg") }
        else { t.at("failure").s("title") };
    Some(detail(kind, motif, words))
}
fn line(t: &Obj, req: &Value, event: &str, at: i64) -> Value {
    let mut fields = req.as_object().cloned().unwrap_or_default();
    fields.extend(obj(json!({ "at": iso(at), "event": event, "task": t.at("id"), "repo": t.at("repo"),
        "machine": crate::util::hostname() })));
    Value::Object(fields)
}
fn answered(t: &Obj, open: &Value, actor: By, at: i64) -> Value {
    let mut out = line(t, open.at("detail"), "answered", at);
    // A request already open before this version has no stored identity.
    let id = open.so("id").map(String::from).unwrap_or_else(|| format!("{}:{}", t.s("id"), open.i("at")));
    out["request_id"] = json!(id);
    out["wait_seconds"] = json!(at.saturating_sub(open.i("at")).max(0) / 1000);
    out["resolved_by"] = json!(actor.word());
    out["by"] = json!(actor.word());
    out
}

/// An immediate answer has no human solicitation and a delay of zero.
pub fn automatic_answer(t: &Obj, decision: &Value) -> Value {
    let at = decision.i("at");
    let mut req = detail(decision.s("kind"), decision.s("motif"), decision.s("text"));
    req["stage"] = t.at("stage").clone();
    if t.b("as") { req["attempt_id"] = t.at("attemptExecution").clone(); }
    let id = format!("{}:auto:{}", t.s("id"), decision.i("version"));
    answered(t, &json!({ "at": at, "detail": req, "id": id }), By::AutoRecommendation, at)
}
pub fn cleared(t: &Obj) -> Option<Value> {
    let open = t.at("measured").at("request");
    open.is_object().then(|| answered(t, open, By::Stale, now()))
}

/// Persist the opening snapshot with the same write that changes the task. Only that change appends its line.
pub fn transition(was: &Obj, t: &mut Obj) -> Option<Value> {
    if t.b("attemptOf") { return None; }
    if ["stage", "armedAt", "link", "etaWake", "ready"].iter().any(|key| was.at(key) != t.at(key))
        && was.at("measured").at("liveRequest") == t.at("measured").at("liveRequest") {
        live(t, None);
    }
    let open = was.at("measured").at("request");
    let current = current(t);
    match (open.is_object(), current) {
        (false, Some(mut detail)) => {
            let at = now();
            detail["stage"] = t.at("stage").clone();
            let id = crate::util::random_hex(16);
            let mut event = line(t, &detail, "asked", at);
            event["request_id"] = json!(id);
            t.obj_mut("measured").put("request", json!({ "at": at, "detail": detail, "id": id }));
            Some(event)
        }
        (true, None) => {
            remove(t, "request");
            let closed = t.b("archivedAt") || ["done", "stopped", "todo"].contains(&t.s("stage")) || (t.b("dropped") && !was.b("dropped"));
            let actor = if closed { By::Stale } else { ACTOR.with(Cell::get) };
            Some(answered(was, open, actor, now()))
        }
        _ => { // A same-wait update cannot change the snapshot, including when an attempt is adopted.
            if open.is_object() { t.obj_mut("measured").put("request", open.clone()); }
            None
        }
    }
}
