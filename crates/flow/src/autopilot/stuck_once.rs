//! A task that needs looking after wakes a coordinator once for each state it is in (`said` in its record): what it was
//! when it woke it (its need, stage, kind, failure and the last time someone acted on it, its file `acted`) is kept, and the same
//! again wakes nothing, also after a start of the board's own in between (a program that ends before it takes its
//! instructions, told again every few minutes). It wakes again when its state or its error changes, when someone acts on
//! it (a board command or key on it writes that time in its folder, a retry counted forgets it: all.rs), or once it went on (checking,
//! review, approval, merge, done). A wake whose turn ends with no command on the task leaves it there: the human hears of
//! it once, by `board.notify`, when it is one only they may unblock (coordinator/jeans_own.rs); else its status line says
//! it is theirs now.
use crate::clock::now;
use crate::coordinator::co::Co;
use crate::json::*;
use crate::store::settings::lookup::setting_text;
use crate::store::tasks::{get, update, Change};

/// What `board.notify`'s command gets as `HERDR_PROJECTS_EVENT`.
pub const EVENT: &str = "bloquée sans suite";
/// Stages where a task went on from what held it: what was said of it before is forgotten.
const ON: [&str; 7] = ["checking", "reviewing", "pushing", "merging", "approval", "done", "tried"];
/// The needs a wake for which, answered with nothing done, leaves the task to the human.
const LEFT_WHEN: [&str; 3] = ["failed", "asks", "blocked"];

/// The task's state as a wake says it: two alike are one state.
pub fn state_of(need: &str, t: &Obj) -> String {
    let f = t.at("failure");
    format!("{need}|{}|{}|{}|{}|{}|{}|{}|{}", t.s("stage"), t.s("kind"), f.s("stage"), f.s("title"), t.b("prFailure"), t.b("mergeFailed"), t.b("syncBlocked"), acted_at(t.s("id")))
}
/// Is this state not the one its last wake said?
pub fn fresh(ap: &Obj, id: &str, state: &str) -> bool { ap.at("said").at(id).s("state") != state }
/// Was anything said of it yet (an older version kept none)?
pub fn known(ap: &Obj, id: &str) -> bool { ap.at("said").at(id).is_object() }
/// This state is the one said now.
pub fn keep(ap: &mut Obj, id: &str, state: &str) {
    let mut all = ap.o("said").cloned().unwrap_or_default();
    all.put(id, json!({ "state": state, "at": now() }));
    ap.put("said", Value::Object(all));
}
/// It wakes again for the same state (a retry counted, all.rs; a task that went on).
pub fn forget(ap: &mut Obj, id: &str) {
    let Some(mut all) = ap.o("said").cloned() else { return };
    if all.remove(id).is_some() { ap.put("said", Value::Object(all)); }
}
/// Only the tasks the board still shows in its area (`seen`, events.rs) are kept.
pub fn prune(ap: &mut Obj, seen: &Obj) {
    let Some(mut all) = ap.o("said").cloned() else { return };
    let n = all.len();
    all.retain(|id, _| seen.contains_key(id));
    if all.len() != n { ap.put("said", Value::Object(all)); }
}
/// Seen with nothing to look after: forgotten once it went on, or is over.
pub fn went_on(ap: &mut Obj, t: &Obj) {
    if t.b("archivedAt") || t.b("mergedAt") || ON.contains(&t.s("stage")) || super::care::over(t) { forget(ap, t.s("id")); }
}
/// Someone acted on this task (a board command or key on it): a stuck state of it wakes again. Kept beside the task, in
/// its folder, not on it: what the task is stays as its own flows wrote it.
pub fn acted(id: &str) {
    let dir = crate::store::files::dir_of(id);
    if dir.is_dir() { let _ = std::fs::write(dir.join(ACTED), now().to_string()); }
}
/// When someone last acted on it (0: never).
pub fn acted_at(id: &str) -> i64 { crate::store::files::read_text(&crate::store::files::dir_of(id).join(ACTED)).and_then(|s| s.trim().parse().ok()).unwrap_or(0) }
const ACTED: &str = "acted";
/// Its wake's turn ended (`wake`: the wake as it was typed in): the tasks it woke for that nobody acted on since, still in
/// the state it said, are left to the human, each once. Given back: those, told after the record is written (`tell`).
pub fn answered(ap: &mut Obj, wake: &Value) -> Vec<String> {
    let at = wake.i("typedAt");
    let mut out = vec![];
    for r in wake.arr("reasons").iter().filter(|r| r.s("why") == "stuck" && LEFT_WHEN.contains(&r.s("need"))) {
        let id = r.t("task");
        let Some(t) = get(&id) else { continue };
        let said = ap.at("said").at(&id).clone();
        if out.contains(&id) || said.b("left") || acted_at(&id) >= at || said.s("state") != state_of(r.s("need"), &t) { continue; }
        let mut all = ap.o("said").cloned().unwrap_or_default();
        let mut one = said.as_object().cloned().unwrap_or_default();
        one.put("left", true);
        all.put(&id, Value::Object(one));
        ap.put("said", Value::Object(all));
        out.push(id);
    }
    out
}
/// Why it is held, in one line: its failure's title, else its status line.
fn why_held(t: &Obj) -> String { let f = t.at("failure").s("title"); crate::store::tasks::one_line(if f.is_empty() { t.s("msg") } else { f }, 200) }
/// The words its status line ends with once it is left to the human.
pub fn left_words(co: &Co) -> String { format!("the {} woke for it and did nothing: yours now", co.name()) }
/// Each task left to the human: one only they may unblock is told by `board.notify`'s command (not the bell, nor
/// `none`); any other says so on its status line.
pub fn tell(co: &Co, ids: &[String]) {
    for id in ids {
        let Some(t) = get(id) else { continue };
        if crate::coordinator::jeans_own::why(&t).is_some() {
            let how = setting_text("board.notify", None);
            if how == "none" || how == "bell" { continue; }
            let title = format!("{} ; {} ; {}", t.s("title"), why_held(&t), left_words(co));
            crate::runner::detached_sh(&how, &[("HERDR_PROJECTS_ID", t.t("id")), ("HERDR_PROJECTS_TITLE", title), ("HERDR_PROJECTS_EVENT", EVENT.into())]);
            continue;
        }
        mark(co, id);
    }
}
/// Its status line says it is the human's now.
fn mark(co: &Co, id: &str) {
    let words = left_words(co);
    let _ = update(id, |t| {
        if t.s("msg").ends_with(&words) { return Ok(Change::Keep); }
        let msg = if t.s("msg").is_empty() { words.clone() } else { format!("{} · {words}", t.s("msg")) };
        t.put("msg", msg);
        Ok(Change::Write)
    });
}
/// A task left to the human whose status line was written again (the board's own start that failed the same way): it
/// says so again, while it stays in that state.
pub fn keep_marked(co: &Co, ap: &Obj, board: &[Obj]) {
    let words = left_words(co);
    for (id, s) in ap.o("said").cloned().unwrap_or_default().iter().filter(|(_, s)| s.b("left")) {
        let Some(t) = board.iter().find(|t| t.s("id") == id.as_str()) else { continue };
        let need = s.s("state").split('|').next().unwrap_or("");
        if t.s("msg").ends_with(&words) || state_of(need, t) != s.s("state") || crate::coordinator::jeans_own::why(t).is_some() { continue; }
        mark(co, id);
    }
}
