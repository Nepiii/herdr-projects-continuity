//! Yes to the suggestion: a task whose agent waits for you may have said which answer it recommends
//! (`report --state blocked --suggest "<text>"`); its key sends that answer to the agent, as if you had typed it.
use super::Effect;
use crate::board::job::Job;
use crate::board::keys::key_name;
use crate::board::state::State;
use crate::json::*;
use crate::shown::ink::Ink;

/// The answer the selected task's agent suggests, while it waits for one: only the wait it was given with (the same
/// words), so a later wait, whatever started it, never sends an old answer.
pub fn of(r: &Obj) -> Option<String> {
    let x = r.at("suggest");
    let text = x.s("text").trim();
    // A row has the task's own words as `raw` (its `msg` is what the row says: shown/states.rs as_row).
    let said = r.get("raw").map(|v| v.as_str().unwrap_or("")).unwrap_or_else(|| r.s("msg"));
    (r.s("stage") == "asks" && !r.b("archivedAt") && x.s("msg") == said
        && crate::actions::blocked::has_visible_text(text)).then(|| text.to_string())
}
/// The key: the suggestion goes to the agent, on whichever machine has the task.
pub fn key(s: &mut State, r: Option<&Obj>, fx: &mut Vec<Effect>) {
    let Some(r) = r else { return s.flash("Select a task whose agent suggests an answer.", Ink::Muted) };
    if r.b("archivedAt") { return s.flash(super::keys::read_only(), Ink::Yellow); }
    let Some(text) = of(r) else { return s.flash(format!("Its agent suggests no answer. {} answers it in your own words.", key_name("talk")), Ink::Muted) };
    if crate::actions::blocked::active(r).is_some() { return super::needs::send(s, r, &text, fx); }
    if r.b("host") {
        let m = s.remotes.get(r.s("host")).map(|m| m.machine.clone()).unwrap_or_default();
        let tag = crate::board::tags::id_say(r, &s.data.keys, &s.scope);
        s.flash(format!("Sending to {tag} on {}…", r.s("host")), Ink::Muted);
        fx.push(Effect::Run(Job::Far { machine: m, host: r.t("host"), action: "tell".into(), req: json!({ "id": r.t("rid"), "text": text, "boardReply": true }), quiet: false }));
    } else {
        fx.push(Effect::Run(Job::Tell { id: r.t("id"), text: text.clone(), fresh: false, quote: true }));
    }
    super::chat::note_sent(s, r.s("id"), &text); // yours in its chat at once, not when it got there
}
