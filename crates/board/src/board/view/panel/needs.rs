//! The short Needs you row and the decision at the top of its full task view.
use super::kit::Kit;
use crate::actions::blocked;
use crate::board::state::State;
use crate::board::tags::{number_tag, row_tag};
use crate::board::update::needs::{self, Button, REPLIES};
use crate::board::view::key_hits::{Action, Hit};
use crate::json::*;
use crate::shown::{ink::{Ink, Inked}, words::{brief, clean}};

pub fn list_question<'a>(s: &State, r: &'a Obj) -> Option<&'a Value> {
    if s.archive_view || s.show != crate::board::update::shows::NEEDS { return None; }
    blocked::active(r)
}

pub fn list(s: &State, r: &Obj) -> Option<Value> {
    let q = list_question(s, r)?;
    let seconds = s.now.saturating_sub(q.i("at")).max(0) / 1000;
    let age = if seconds >= 86400 { format!("{} j", seconds / 86400) }
        else if seconds >= 3600 { format!("{} h", seconds / 3600) }
        else if seconds >= 60 { format!("{} min", seconds / 60) }
        else { format!("{seconds} s") };
    Some(json!({ "tag": row_tag(r, &s.data.keys), "question": q.s("text"), "motif": q.s("motif"), "age": age }))
}

pub fn row(s: &State, r: &Obj, w: usize) -> Option<Inked> {
    let q = list(s, r)?;
    let left = Inked::plain(format!(" {}  ", q.s("tag")));
    let right = Inked::of(format!("  {}  {} ", q.s("motif"), q.s("age")), Ink::Muted).cut(w / 2);
    let room = w.saturating_sub(left.width() + right.width());
    Some(left.add(Inked::plain(q.s("question")).fit(room)).add(right).cut(w))
}

pub fn card<'a>(s: &State, r: &'a Obj) -> Option<&'a Value> {
    if !needs::viewing(s, r) { return None; }
    if let Some(q) = blocked::active(r) { return Some(q); }
    // Keep the answered card visible only in the detail that was already open.
    let q = r.at("answeredQuestion");
    (q.b("answeredAt") && !r.b("archivedAt")).then_some(q)
}

pub fn answer(r: &Obj, q: &Value) -> String {
    let at = q.i("answeredAt").max(q.i("at"));
    let snap = r.at("snap");
    let talk = if snap.at("talk").s("who") == "reviewer" { snap.at("workerTalk") } else { snap.at("talk") };
    let text = talk.arr("list").iter().rev().find(|m| m.s("who") == "them" && m.i("at") >= at && m.b("text"))
        .map(|m| m.s("text")).or_else(|| (!talk.b("readable") && r.at("handled").i("at") > at && r.b("said")).then(|| r.s("said")));
    text.map(|s| brief(s, 160, "…")).unwrap_or_default()
}

pub fn recommendation(r: &Obj, q: &Value) -> String {
    if q.b("answeredAt") { q.t("suggest") } else { crate::board::update::suggest::of(r).unwrap_or_default() }
}

fn words(k: &Kit, text: &str, bullet: bool) -> Vec<Inked> {
    Kit::wrap_at(text, k.w.saturating_sub(if bullet { 4 } else { 2 }).max(1)).into_iter().enumerate()
        .map(|(i, l)| Inked::plain(if bullet && i == 0 { "  • " } else if bullet { "    " } else { "  " }).add(l))
        .collect()
}

pub fn lines(s: &State, r: &Obj, q: &Value, w: usize) -> (Vec<Inked>, Vec<Hit>) {
    let k = Kit::new(w);
    let d = needs::detail(s).unwrap();
    let tag = number_tag(r, &s.data.keys, &s.scope, true);
    let title = clean(r.s("title"));
    let mut lines = vec![Inked::plain(format!(" {tag} · {title}")).bold().cut(w), Inked::new(), Inked::plain(" QUESTION").bold()];
    lines.extend(words(&k, q.s("text"), false));
    let response = answer(r, q);
    if !response.is_empty() {
        lines.push(Inked::of(" Réponse de l’agent", Ink::Muted).bold());
        lines.extend(words(&k, &response, false));
    }
    lines.push(Inked::plain(" JE RECOMMANDE").bold());
    let recommendation = recommendation(r, q);
    lines.extend(words(&k, &recommendation, false));
    lines.push(Inked::plain(" POURQUOI").bold());
    for why in q.arr("pourquoi") { lines.extend(words(&k, why.as_str().unwrap_or(""), true)); }
    let mut hits = Vec::new();
    if !q.b("answeredAt") {
        let mut buttons = Inked::spaces(2);
        for (label, action) in ["[ Oui ]", "[ Non ]", "[ Répondre autre chose… ]"].into_iter().zip(REPLIES) {
            let enabled = action != Button::Yes || !recommendation.is_empty();
            let button = Inked::of(label, if enabled { Ink::Soft } else { Ink::Muted }).bold();
            let button = if enabled && d.focus == Some(action) { button.inv() } else { button };
            if buttons.width() + button.width() > w && buttons.width() > 2 {
                lines.push(buttons);
                buttons = Inked::spaces(2);
            }
            if enabled {
                hits.push(Hit { row: lines.len(), from: buttons.width(), to: buttons.width() + button.width(), action: Action::Needs(action) });
            }
            buttons = buttons.add(button).add(Inked::spaces(2));
        }
        lines.push(buttons);
    }
    let caret = if d.expanded { '▾' } else { '▸' };
    let details = Inked::of(format!(" {caret} Détails"), Ink::Soft).bold();
    let details = if d.focus == Some(Button::Details) { details.inv() } else { details };
    hits.push(Hit { row: lines.len(), from: 1, to: details.width(), action: Action::Needs(Button::Details) });
    lines.push(details);
    (lines, hits)
}
