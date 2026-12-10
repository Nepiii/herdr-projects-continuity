//! Your correction of a choice (`choix corriger`): your words, the choice and its commit go to the agent of an open task
//! as your message, as `tell` sends it; for a finished one (done, or archived) a new task of the same repo is delegated
//! with them. The open tasks here that have the corrected one in their `--after` are told; those of another machine ask
//! (after/corrected.rs). What `tell` refuses to an open task goes into its description.
use super::filing::{add, AddOpts};
use super::reread::{answered, commit_words, keep, waits};
use super::start::delegate;
use super::talk::tell;
use crate::after::{after_of, handed, say};
use crate::err::Res;
use crate::herdr::cli::as_session;
use crate::json::*;
use crate::store::inbox::queue_text;
use crate::store::repos::folder_of;
use crate::store::said_by::note_person;
use crate::store::tasks::{change_with, find, list, remove, set, update, update_wait, Change, ListOpts, Task};

pub fn over(t: &Task) -> bool { t.s("stage") == "done" || t.b("archivedAt") }
/// Not started: a message waits for its first prompt, so that it neither starts it nor ends its wait.
fn before_start(t: &Task) -> bool { ["queued", "after", "starting", "setup"].contains(&t.s("stage")) }
fn the_choice(c: &Value) -> String {
    let commit = if c.b("commit") { c.t("commit") } else { format!("{} (it changes no file)", commit_words(c)) };
    format!("The choice:\n- Question: {}\n- Option taken: {}\n- Why: {}\n- Commit: {commit}", c.s("question"), c.s("option"), c.s("pourquoi"))
}
fn undo(c: &Value) -> String { if c.b("commit") { format!("Undo it with git revert {}, or correct it with a new change", c.s("commit")) } else { "It has no commit to git revert: correct it with a new change if one is needed".into() } }
/// What the agent of an open task is sent.
fn message(t: &Task, c: &Value, text: &str) -> String {
    format!("{text}\n\nThis corrects choice {} of this task ({}).\n\n{}\n\n{}, then go on as usual.", c.t("n"), t.s("id"), the_choice(c), undo(c))
}
/// What a task after it is told.
pub fn told_after(t: &Task, c: &Value, text: &str) -> String {
    format!("The human corrected choice {} of {} ({}), which this task is after. Their words:\n\n{text}\n\n{}\n\nLook again at what you take from it.", c.t("n"), say(t.s("id")), t.s("id"), the_choice(c))
}
/// The new task for a finished one, with an agent on it: in its repo, with its coordinator.
fn new_task(t: &Task, c: &Value, text: &str) -> Res<Task> {
    let (id, was) = (t.s("id"), handed::of(t.s("id")));
    let landed = [("pull request", was.t("pr")), ("merge commit", was.t("commit"))].into_iter().filter(|(_, v)| !v.is_empty()).map(|(k, v)| format!(", {k} {v}")).collect::<String>();
    let description = format!("{text}\n\nThis corrects choice {} of {} ({id}) \"{}\", which is finished{landed}.\n\n{}\n\n{}. Where the work was squashed into one merge commit, the choice's own commit is on no branch any more: its object may still be in the repo.", c.t("n"), say(id), t.s("title"), the_choice(c), undo(c));
    let new = add(&folder_of(id), &format!("Correct a choice of {}: {}", say(id), c.s("question")), AddOpts { description, ..Default::default() })?;
    let started = set(new.s("id"), json!({ "corrects": { "id": id, "n": c.i("n") }, "coordinator": t.at("coordinator"), "coordinatorSocket": t.at("coordinatorSocket") })).and_then(|_| delegate(new.s("id"), vec![]));
    if started.is_err() { remove(new.s("id")); }
    started
}
/// Sent by `tell`, in the herdr session of its task; never to one that has ended, whenever it did.
fn tell_there(t: &Task, text: &str) -> Res<()> {
    let send = || tell(t.s("id"), text, false).map(|_| ()); // the board's way, which starts no done task again
    match t.at("link").s("socket") { "" => send(), s => as_session(s, send) }
}
/// `tell` refused it to an open task: added to its description, once, with `and` in the same change. It reads it as it
/// starts or goes on.
fn describe(id: &str, text: &str, and: impl FnOnce(&mut Task)) -> Res<()> {
    update(id, |t| {
        if over(t) { crate::fail!("{id} is finished."); }
        let was = t.t("description");
        if !was.contains(text) { t.put("description", if was.is_empty() { text.to_string() } else { format!("{was}\n\n{text}") }); }
        and(t);
        Ok(Change::Write)
    }).map(|_| ())
}
const DESCRIBED: &str = "ajoutée à sa description";
/// A task after the corrected one is told: whether it was sent, or is in its description.
pub fn tell_after(id: &str, text: &str) -> Res<bool> {
    let t = find(id)?;
    if over(&t) { crate::fail!("{id} is finished."); }
    let sent = if !before_start(&t) && !["todo", "progress"].contains(&t.s("stage")) { tell_there(&t, text) }
        else { change_with(id, 10000, false, |t| { if over(t) { crate::fail!("{id} is finished."); } Ok(Change::Write) }, || queue_text(id, text, Obj::new())).map(|_| ()) };
    match sent { Ok(()) => Ok(true), Err(_) => describe(id, text, |_| {}).map(|_| false) }
}
/// `by`: "coordinator" when one passed it on for you, else "".
pub fn correct(reference: &str, n: i64, text: &str, by: &str) -> Res<(Task, Value, String)> {
    let text = text.trim();
    let id = find(reference)?.t("id");
    if text.is_empty() { crate::fail!("{id}: a correction needs your words."); }
    answered(&id, || {
        let t = find(&id)?;
        let c = waits(&t, n)?;
        let answer = |t: &mut Task, task: &str| {
            let mut a = obj(json!({ "reponse": "corriger", "texte": text, "choix": { "n": n, "question": c.at("question"), "option": c.at("option"), "pourquoi": c.at("pourquoi"), "commit": c.at("commit") } }));
            if !task.is_empty() { a.put("tache", task); }
            let mut all = t.arr("choix").to_vec();
            if let Some(x) = all.iter_mut().find(|x| x.i("n") == n) { keep(x, &c, a, by); }
            t.put("choix", all);
        };
        let words = message(&t, &c, text);
        let you = if by.is_empty() { crate::who_speaks::speaker() } else { by };
        // Not started: kept for its first prompt together with the answer, or neither.
        let sent = if over(&t) { Ok(false) } else if before_start(&t) {
            change_with(&id, 10000, false, |t| {
                if !before_start(t) { crate::fail!("{id} is {} now: nothing was sent. Try again.", t.s("stage")); }
                answer(t, "");
                Ok(Change::Write)
            }, || { note_person(&id, you, &words); queue_text(&id, &words, Obj::new()) }).map(|_| true)
        } else {
            note_person(&id, you, &words);
            tell_there(&t, &words).and_then(|_| update_wait(&id, 10000, |t| { answer(t, ""); Ok(Change::Write) }).map(|_| true))
        };
        // Finished, or ended before it could be sent.
        let t = find(&id)?;
        let how = match sent {
            Ok(true) => "sent to its agent".to_string(),
            Err(_) if !over(&t) => { describe(&id, &words, |t| answer(t, ""))?; DESCRIBED.to_string() }
            _ => {
                let new = new_task(&t, &c, text)?;
                update_wait(&id, 10000, |t| { answer(t, new.s("id")); Ok(Change::Write) })?;
                format!("a new task, {}, corrects it", say(new.s("id")))
            }
        };
        let (mut told, mut not) = (vec![], vec![]);
        for d in list(ListOpts::default()).iter().filter(|d| !over(d) && d.s("id") != id && after_of(d).iter().any(|x| *x == id)) {
            match tell_after(d.s("id"), &told_after(&t, &c, text)) { Ok(true) => told.push(say(d.s("id"))), Ok(false) => not.push(format!("{} ({DESCRIBED})", say(d.s("id")))), Err(e) => not.push(format!("{} ({})", say(d.s("id")), e.msg)) }
        }
        let said: String = [("Sent", told), ("Not sent", not)].into_iter().filter(|(_, v)| !v.is_empty()).map(|(k, v)| format!(" {k}, as after it: {}.", v.join(", "))).collect();
        let t = find(&id)?;
        let c = t.arr("choix").iter().find(|c| c.i("n") == n).cloned().unwrap_or_default();
        Ok((t, c, format!("{id}: choice {n} corrected, {how}.{said}")))
    })
}
