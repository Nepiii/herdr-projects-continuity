//! `list` on the command line: this machine's tasks, then each other machine's that answers, named by its machine
//! first (`vm-b:WEB-108`), and a line for each machine that did not answer, with why (remote/everywhere.rs). `--here`
//! keeps to this machine. This machine's tasks are named by it too (`Mac:WEB-1`), as `herdr-projects machines` names it.
use super::flags::Args;
use crate::json::*;
use crate::remote::everywhere::{key_there, lists};
use crate::store::keys::{repo_keys, say_id, tag_of};

/// Does a task go in this list: the archive or not, and the words looked for (its number and tag too: 134, #134,
/// hsw-134), `named` the name it goes by.
fn wanted(t: &Obj, named: &str, a: &Args, q: &str) -> bool {
    let shown = if a.flags.b("archived") { t.b("archivedAt") } else { a.flags.b("all") || !q.is_empty() || !t.b("archivedAt") };
    shown && (q.is_empty() || format!("{named} #{} {} {} {} {} {} {}", t.t("n"), t.s("id"), t.s("title"), t.s("note"), t.t("state"), t.s("shownApp"), t.s("description")).to_lowercase().contains(q))
}
/// The tasks of `tasks` (this machine's board), then the other machines', as --json gives them and as a person reads them.
pub fn list(tasks: Vec<Obj>, a: &Args, line: &dyn Fn(&Obj, &str, bool) -> String, brief: &dyn Fn(&Obj) -> Value) -> (Value, String) {
    let q = a.flags.get("query").filter(|v| !matches!(v, Value::Bool(_))).map(text).unwrap_or_default().trim().to_lowercase();
    let keys = repo_keys();
    let heard = if a.flags.b("here") { vec![] } else { lists() };
    // This machine named too: the name that `details` and the others take back.
    let me = crate::remote::resolve::me();
    let local = |t: &Obj| format!("{me}:{}", say_id(t.s("id"), &keys));
    let mine: Vec<Obj> = tasks.into_iter().filter(|t| wanted(t, &format!("{} {}", tag_of(t.s("id"), &keys), local(t)), a, &q)).collect();
    let mut v: Vec<Value> = mine.iter().map(|t| { let mut b = brief(t); if let Some(o) = b.as_object_mut() { o.put("machine", me.clone()); } b }).collect();
    // This machine's lines named by its key, from the task's own id (`local`): never put in the words of a line, which
    // can name another machine's task by its id there (`queued after vm-a:web/1`, after/far.rs: say).
    let mut lines: Vec<String> = mine.iter().map(|t| line(t, &local(t), false)).collect();
    let mut silent_ones = vec![];
    for h in heard {
        match &h.answer {
            // Its id with its machine first, from its own field; the tasks its words name (its note) written with its
            // machine too, by its own names (remote/words.rs); its title as it sent it.
            Ok(theirs) => for t in theirs.iter().filter(|t| wanted(t, &format!("{}:{} {}:{}", h.label, t.s("id"), h.label, key_there(t)), a, &q)) {
                let id = format!("{}:{}", h.label, t.s("id"));
                let mut b = brief(t);
                crate::remote::words::all(&h.label, &h.names, &mut b);
                if let Some(o) = b.as_object_mut() { o.put("id", id.clone()); o.put("machine", h.label.clone()); }
                let mut t = t.clone();
                if t.b("note") { t.put("note", b.at("msg").clone()); }
                v.push(b);
                lines.push(line(&t, &id, true));
            },
            Err(why) => { v.push(json!({ "machine": h.label, "unreachable": why })); silent_ones.push(h.line(why)); }
        }
    }
    let mut text = if lines.is_empty() { "No tasks.".to_string() } else { lines.join("\n") };
    for s in &silent_ones { text.push_str(&format!("\n{s}")); }
    (Value::Array(v), text)
}
