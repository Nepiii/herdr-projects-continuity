//! The decision controls on a structured Needs you question.
use super::Effect;
use crate::actions::blocked;
use crate::board::{job::Job, keys::{is, Press, K}, state::{Mode, State}};
use crate::json::*;
use crate::shown::ink::Ink;

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Button { Yes, No, Other, Details }

pub const REPLIES: [Button; 3] = [Button::Yes, Button::No, Button::Other];

#[derive(Default)]
pub struct Detail {
    pub id: String,
    pub expanded: bool,
    pub composing: Option<i64>,
    pub focus: Option<Button>,
}

pub fn open(s: &mut State) {
    s.needs_detail = s.current().filter(|r| blocked::active(r).is_some())
        .map(|r| Detail { id: r.t("id"), ..Default::default() });
}

pub fn detail(s: &State) -> Option<&Detail> {
    s.needs_detail.as_ref().filter(|d| s.full && d.id == s.sel && s.editing.is_none())
}

pub fn viewing(s: &State, r: &Obj) -> bool {
    detail(s).is_some_and(|d| d.id == r.s("id") && !r.b("archivedAt")
        && (blocked::active(r).is_some() || r.at("answeredQuestion").b("answeredAt")))
}

pub fn press(s: &mut State, button: Button, fx: &mut Vec<Effect>) {
    if detail(s).is_none() || s.mode != Mode::New || !s.value().trim().is_empty() { return; }
    if button == Button::Details {
        let d = s.needs_detail.as_mut().unwrap();
        d.expanded = !d.expanded;
        s.panel_top = 0;
        return;
    }
    let Some(r) = s.current().cloned() else { return };
    if button == Button::Other {
        let Some(question) = blocked::active(&r) else { return };
        s.needs_detail.as_mut().unwrap().composing = Some(question.i("version"));
        s.reply = true;
        s.reply_id = s.sel.clone();
        return;
    }
    let value = if button == Button::Yes { super::suggest::of(&r).unwrap_or_default() } else { "non".into() };
    send(s, &r, &value, fx);
}

pub fn send(s: &mut State, r: &Obj, text: &str, fx: &mut Vec<Effect>) {
    let Some(question) = blocked::active(r).filter(|_| !text.trim().is_empty()).cloned() else {
        return s.flash("La question ou la réponse a changé. Relisez la tâche.", Ink::Yellow);
    };
    let job = if r.b("host") {
        let machine = s.remotes.get(r.s("host")).map(|m| m.machine.clone()).unwrap_or_default();
        Job::Far { machine, host: r.t("host"), action: "decision".into(), req: json!({ "id": r.s("rid"), "text": text, "question": question }), quiet: false }
    } else { Job::Decision { id: r.t("id"), text: text.into(), question } };
    fx.push(Effect::Run(job));
    if let Some(d) = s.needs_detail.as_mut() { d.composing = None; d.focus = None; }
}

pub fn key(s: &mut State, p: &Press, fx: &mut Vec<Effect>) -> bool {
    let Some(d) = detail(s) else { return false };
    if s.menu.is_some() || s.ask.is_some() || s.mode != Mode::New { return false; }
    if let Some(version) = d.composing {
        if is(p, K::Enter) && !s.value().trim().is_empty() {
            if let Some(r) = s.current().filter(|r| blocked::active(r).is_some_and(|q| q.i("version") == version)).cloned() {
                let text = s.value();
                send(s, &r, text.trim(), fx);
                if !fx.is_empty() { s.input.set_text(""); }
            } else {
                s.flash("La question a changé. Relisez la tâche.", Ink::Yellow);
            }
            return true;
        }
        if is(p, K::Back) && s.value().is_empty() {
            s.needs_detail.as_mut().unwrap().composing = None;
            return true;
        }
        return false;
    }
    if !s.value().is_empty() { return false; }
    if is(p, K::Filter) || is(p, K::FilterBack) {
        let mut buttons = Vec::new();
        if let Some(r) = s.current().filter(|r| blocked::active(r).is_some()) {
            let has_recommendation = super::suggest::of(r).is_some();
            buttons.extend(REPLIES.into_iter().filter(|b| *b != Button::Yes || has_recommendation));
        }
        buttons.push(Button::Details);
        let at = d.focus.and_then(|f| buttons.iter().position(|b| *b == f));
        let next = if is(p, K::Filter) { at.map_or(0, |n| (n + 1) % buttons.len()) }
            else { at.map_or(buttons.len() - 1, |n| (n + buttons.len() - 1) % buttons.len()) };
        s.needs_detail.as_mut().unwrap().focus = Some(buttons[next]);
        s.panel_top = 0;
        return true;
    }
    if is(p, K::Enter) && let Some(button) = d.focus {
        press(s, button, fx);
        return true;
    }
    false
}
