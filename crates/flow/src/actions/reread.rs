//! The choices to reread: every choice of this machine's tasks (done and archived ones too) that nobody has answered.
//! One to be confirmed (`aConfirmer`) is not among them. An answer is kept on the choice: `relu` {reponse, par, at}, with `texte`, `choix` (as it was) and
//! `tache` for a correction (correct.rs); a
//! choice its agent reports again is to reread again, its earlier answers in `relusAvant` (choices.rs).
use crate::err::Res;
use crate::json::*;
use crate::store::files::{me, with_lock_wait};
use crate::store::tasks::{find, list, update, Change, ListOpts, Task};

/// The choices of a task (or of its row) to reread.
pub fn of(t: &Obj) -> Vec<&Value> { if t.b("attemptOf") { return vec![]; } t.arr("choix").iter().filter(|c| !truthy(c.at("aConfirmer")) && !c.at("relu").is_object()).collect() }
/// A choice's commit, as a person reads it.
pub fn commit_words(c: &Value) -> String { if c.b("commit") { c.s("commit").chars().take(10).collect() } else { "sans commit".into() } }
/// A choice in one line, whole.
pub fn line(c: &Value) -> String { format!("Choice {} · {} · {} → {} · {}", c.t("n"), commit_words(c), c.s("question"), c.s("option"), c.s("pourquoi")) }
/// What an answer says: `ok, jean, 24/11 08:12`; a correction's also its words, and the task it added.
pub fn answer_words(c: &Value) -> String {
    let r = c.at("relu");
    if !r.is_object() { return "not yet".into(); }
    let more: String = [r.s("texte"), r.s("tache")].into_iter().filter(|v| !v.is_empty()).map(|v| format!(", {}", v.split_whitespace().collect::<Vec<_>>().join(" "))).collect();
    format!("{}, {}, {}{more}", r.s("reponse"), r.s("par"), crate::shown::words::when(r.i("at")))
}
/// Every choice to reread on this machine, oldest first, each with its task.
pub fn all() -> Vec<(Task, Value)> {
    let mut out: Vec<(Task, Value)> = list(ListOpts { include_archived: true, ..Default::default() }).into_iter()
        .flat_map(|t| of(&t).into_iter().cloned().map(|c| (t.clone(), c)).collect::<Vec<_>>()).collect();
    out.sort_by_key(|(t, c)| (c.i("at"), t.t("id"), c.i("n")));
    out
}
/// The choice of this number, which waits for an answer.
pub fn waits(t: &Task, n: i64) -> Res<Value> {
    let id = t.s("id");
    let Some(c) = t.arr("choix").iter().find(|c| c.i("n") == n && !t.b("attemptOf")) else { crate::fail!("{id} has no choice {n} to reread.") };
    if truthy(c.at("aConfirmer")) { crate::fail!("{id}: choice {n} is to confirm: it is not among those to reread."); }
    if c.at("relu").is_object() { crate::fail!("{id}: choice {n} was answered already ({}).", answer_words(c)); }
    Ok(c.clone())
}
/// One answer to a task's choices at a time.
pub fn answered<T>(id: &str, f: impl FnOnce() -> Res<T>) -> Res<T> { with_lock_wait(&format!("relu:{id}"), 10000, f) }
/// An answer kept on choice `x`, given to it as it was in `seen`: reported again since, it is one of its earlier answers.
pub fn keep(x: &mut Value, seen: &Value, mut answer: Obj, by: &str) {
    answer.put("par", if by.is_empty() { me() } else { by.to_string() }); answer.put("at", crate::clock::now());
    if x.at("commit") == seen.at("commit") && x.at("at") == seen.at("at") { x["relu"] = Value::Object(answer); return; }
    answer.put("commit", seen.at("commit").clone());
    let mut before = x.arr("relusAvant").to_vec();
    before.push(Value::Object(answer));
    x["relusAvant"] = Value::Array(before);
}
/// `ok`: the choice leaves the list, with who said so and when.
pub fn ok(reference: &str, n: i64, by: &str) -> Res<(Task, Value)> {
    let id = find(reference)?.t("id");
    let mut said = Value::Null;
    let t = answered(&id, || update(&id, |t| {
        let c = waits(t, n)?;
        let mut all = t.arr("choix").to_vec();
        if let Some(x) = all.iter_mut().find(|x| x.i("n") == n) { keep(x, &c, obj(json!({ "reponse": "ok" })), by); said = x.clone(); }
        t.put("choix", all);
        Ok(Change::Write)
    }))?;
    Ok((t, said))
}
/// A choice reported again (choices.rs): the answer the one before had is kept with it, beside those before that.
pub fn carry(was: &Value, now: &mut Obj) {
    let mut before = was.arr("relusAvant").to_vec();
    if was.at("relu").is_object() { let mut r = was.at("relu").clone(); r["commit"] = was.at("commit").clone(); before.push(r); }
    if !before.is_empty() { now.put("relusAvant", before); }
}
