//! The full-page question, its context and the latest messages the task's agent wrote.
use super::{kit::Kit, Ctx};
use crate::json::*;
use crate::shown::ink::Ink;

pub fn question(k: &mut Kit, r: &Obj) {
    if r.s("state") != "blocked" || !crate::shown::states::needs_you(r) { return; }
    // A reopened task keeps its merged PR. An active ask belongs to the current conversation.
    let asks = r.s("stage") == "asks";
    if !asks && crate::shown::words::merged(r) { return; }
    let raw = r.s("raw");
    let question = r.at("question");
    let message = if asks && question.s("msg") == raw && question.b("text") { question.s("text") }
        else if raw.trim().is_empty() { r.s("msg") } else { raw };
    let mut context = Vec::new();
    if r.b("summary") && r.s("summary") != message { context.push(("Work", r.t("summary"))); }
    if let Some(suggested) = crate::board::update::suggest::of(r) { context.push(("Suggested reply", suggested)); }
    if r.at("snap").b("tree") { context.push(("Worktree", r.at("snap").t("tree"))); }
    if r.at("snap").b("branch") { context.push(("Branch", r.at("snap").t("branch"))); }
    if !message.is_empty() || !context.is_empty() {
        k.alert(Ink::RadarBlocked, "Needs you", message, &context);
    }
}

pub fn exchanges(k: &mut Kit, r: &Obj) {
    let talk = super::super::talk::talk(r);
    let mut lines = Vec::new();
    for part in talk.parts.iter().filter(|p| p.note.is_empty()) {
        lines.extend(k.fact_text(&part.by, &part.text));
    }
    k.text("Échanges", lines, 1, false);
}

pub fn messages(k: &mut Kit, c: &Ctx, r: &Obj, told: &str) {
    let talk = super::super::talk::talk(r);
    let lines: Vec<_> = talk.parts.iter().filter(|p| !p.sent && p.note.is_empty() && p.text != told)
        .rev().take(4).collect();
    if !lines.is_empty() {
        let label = if talk.raw { "On the agent's screen now" } else if talk.who == "reviewer" { "Latest messages from the reviewer" } else { "Latest messages from the agent" };
        let content = lines.into_iter().rev().flat_map(|p| std::iter::once(crate::shown::ink::Inked::new()).chain(k.wrap(&p.text))).skip(1).collect();
        k.text(label, content, 1, talk.raw);
    } else if c.agent && r.b("said") && r.s("said") != told {
        let content = k.wrap(r.s("said"));
        k.text("Latest message from the agent", content, 1, false);
    }
    if talk.who == "reviewer" && r.at("snap").at("workerTalk").b("readable") {
        let worker = r.at("snap").at("workerTalk");
        let mut content = vec![k.head("Latest messages from the agent", None)];
        for (i, msg) in worker.arr("list").iter().filter(|m| m.s("who") == "them").enumerate() {
            if i > 0 { content.push(crate::shown::ink::Inked::new()); }
            content.extend(k.wrap(msg.s("text")));
        }
        if content.len() > 1 { k.part(content); }
    }
}
