//! Delivering a structured answer without resolving its question before Herdr accepts the prompt.
use super::{blocked, shared::{say, Said}, talk};
use crate::clock::now;
use crate::err::Res;
use crate::flow;
use crate::json::*;
use crate::store::files::with_lock_wait;
use crate::store::tasks::{find, get, update_wait, Change, Task};

pub(super) fn send(id: &str, text: &str, by: &str, question: &Value) -> Res<Said> {
    if text.trim().is_empty() { crate::fail!("Écrivez votre réponse."); }
    let id = find(id)?.t("id");
    // Serialize answers, without holding the task's lock during a prompt. New reports may still go through.
    with_lock_wait(&format!("decision:{id}"), 0, || {
        let mut t = find(&id)?;
        check(&t, question)?;
        flow::git::cancel_auto_merge(&t)?;
        let pane = t.at("link").s("pane");
        if pane.is_empty() || flow::task::h(&t).agent_get(pane)?.is_none() {
            t = resume(&t)?;
            check(&t, question)?;
        }
        flow::dialog::close(&t); // the agent's own window, if it opened one after it asked: a login prompt stays
        let sent_at = now();
        let link = t.at("link");
        let prompt = crate::submit::hand_late(&flow::task::h(&t), link.s("pane"), || {
            let current = get(&id)?;
            (blocked::active(&current) == Some(question) && current.at("link") == link).then(|| text.to_string())
        }).map_err(|e| format!("Non envoyé, réessayer. {e}"))?;
        let Some((mark, confirmed)) = prompt else { crate::fail!("La question a changé. Relisez la tâche."); };
        if !confirmed { crate::fail!("Herdr n’a pas confirmé la livraison."); }

        let _actor = crate::who_speaks::resolution(by);
        crate::store::said_by::note_person(&id, by, text);
        crate::store::said_by::note_board(&id, text);
        let mut resolved = false;
        let saved = update_wait(&id, 10000, |current| {
            if blocked::active(current) != Some(question) { return Ok(Change::Keep); }
            talk::rearm_from(&t, current, false, true, true)?;
            current.obj_mut("answeredQuestion").put("answeredAt", sent_at);
            current.put("armedAt", sent_at);
            crate::submit::record_sent(current, mark, text, false);
            resolved = true;
            Ok(Change::Write)
        })?;
        if resolved {
            flow::sidebar::tell_sidebar(&saved);
            if crate::finish::review_limit::in_your_place(&t).is_some() { crate::finish::coordinator_yes::tell(&saved); }
        }
        Ok(say(saved, "Sent to the agent"))
    })
}

fn check(t: &Task, question: &Value) -> Res<()> {
    if blocked::active(t) != Some(question) { crate::fail!("La question a changé. Relisez la tâche."); }
    crate::finish::review_limit::refuse_session(t)?;
    crate::limits::budget::held(t)?;
    flow::live::assert_live(t)
}

fn resume(t: &Task) -> Res<Task> {
    use crate::delegate::launch::{resumable, resume_waiting};
    if !resumable(t) || crate::runner::runner_alive(t) {
        crate::fail!("L’agent n’est pas disponible pour recevoir la réponse.");
    }
    let id = t.s("id");
    let current = if t.b("asleep") { crate::sleep::wake::reopen_space(id)?.2 }
        else { crate::delegate::jobs::reopen(id, false)?.2 };
    check(&current, t.at("question"))?;
    resume_waiting(id, current.s("session"))?;
    find(id)
}
