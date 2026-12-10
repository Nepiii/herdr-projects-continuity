//! The corrections of a task's choices (actions/correct.rs), for the tasks of another machine that are after it. That
//! machine is the one that names this one (`--after vm-yew:ela/3`), so it asks: the answer about a task (far_ask.rs) has
//! its corrections, and what each task here heard already is kept on it (`farSeen`, by far task).
use super::after_of;
use super::far::{heard, is_far};
use crate::actions::correct::{over, tell_after, told_after};
use crate::json::*;
use crate::store::tasks::{update_wait, Change, Task};

/// Those of a task here: {key, text}, each with the choice as it was then.
pub fn of(t: &Task) -> Vec<Value> {
    t.arr("choix").iter().flat_map(|c| c.arr("relusAvant").iter().chain(std::iter::once(c.at("relu"))).map(|r| (c.i("n"), r))).filter(|(_, r)| r.s("reponse") == "corriger")
        .map(|(n, r)| json!({ "key": format!("{n}:{}", r.i("at")), "text": told_after(t, r.at("choix"), r.s("texte")) })).collect()
}
/// The keys of an answer, as they are kept.
pub fn keys(a: &Value) -> Vec<Value> { a.arr("corrections").iter().map(|c| c.at("key").clone()).collect() }
/// What a task put after these has heard: what it heard of those it was after already, and of the others all there is
/// now (the machine just answered for them), as it takes their work as it is.
pub fn link(t: &mut Task, deps: &[String]) {
    let (was, now) = (t.o("farSeen").cloned().unwrap_or_default(), heard());
    let before = after_of(t);
    let seen: Obj = deps.iter().filter(|d| is_far(d)).map(|d| (d.clone(), if before.contains(d) { was.get(d).cloned().unwrap_or(json!([])) } else { json!(now.at("tasks").at(d).arr("corrections")) })).collect();
    if seen.is_empty() { t.del("farSeen"); } else { t.put("farSeen", seen); }
    t.put("after", deps.to_vec());
}
/// What a machine said of `far` goes once to every open task here after it, as `tell` sends it.
pub fn take(tasks: &[Task], far: &str, a: &Value) {
    let all = a.arr("corrections");
    for d in tasks.iter().filter(|d| !all.is_empty() && !over(d) && after_of(d).iter().any(|x| x == far)) {
        let mut new = vec![];
        let _ = update_wait(d.s("id"), 10000, |t| {
            if over(t) || !after_of(t).iter().any(|x| x == far) { return Ok(Change::Keep); }
            let mut seen = t.at("farSeen").arr(far).to_vec();
            new = all.iter().filter(|c| !seen.contains(c.at("key"))).map(|c| c.t("text")).collect();
            if new.is_empty() { return Ok(Change::Keep); }
            seen.extend(keys(a));
            t.obj_mut("farSeen").put(far, seen);
            Ok(Change::Write)
        });
        let label = far.split(':').next().unwrap_or("");
        for text in new { let _ = tell_after(d.s("id"), &format!("On {label}: {text}")); }
    }
}
