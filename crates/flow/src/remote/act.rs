//! A task of another machine acted on from the command line, named by its machine first (`tell vm-b:web/7 <text>`):
//! the action goes to that machine's door (`do`), as the board's keys send it there, and its answer is the command's.
//! So a coordinator (its autopilot too) looks after the tasks it added on another machine as it does its own: `details`
//! reads there what its agent asks or why it failed.
use crate::err::Res;
use crate::json::*;

/// The commands that reach another machine's task, and the door's action for each.
const ACTIONS: [(&str, &str); 7] = [("tell", "tell"), ("retry", "retry"), ("stop", "stop"), ("archive", "archive"), ("approve", "approve"), ("delegate", "delegate"), ("details", "details")];
/// Some: the command named another machine's task, and this is what that machine answered.
/// `by_autopilot`: it runs in an autopilot turn, and that machine holds its yes to the rules of one (remote.rs: door).
pub fn far_command(cmd: &str, pos: &[String], flags: &Obj, by_autopilot: bool) -> Res<Option<(Value, String)>> {
    let Some((_, action)) = ACTIONS.iter().find(|(c, _)| *c == cmd) else { return Ok(None) };
    let Some((label, rid)) = pos.get(1).and_then(|r| crate::after::far::split(r)) else { return Ok(None) };
    if crate::after::circle::is_me(&label) { return Ok(None); }
    // A name two machines share (or this machine's) is refused, as a reading refuses it (remote/resolve.rs): never the first.
    let Some(m) = super::resolve::acted_on(&label, &super::machines())? else { return Ok(None) };
    let text = pos.iter().skip(2).cloned().collect::<Vec<_>>().join(" ");
    // An autopilot turn's yes is an action of its own there, `pilot-approve`, which only a machine that checks it knows:
    // one that does not answers that it has no such action, and nothing is approved.
    let action = if *action == "approve" && by_autopilot { "pilot-approve" } else { *action };
    let mut req = obj(json!({ "action": action, "id": rid, "text": text, "anyway": flags.b("anyway"), "autopilot": by_autopilot, "by": crate::who_speaks::speaker() }));
    if ["delegate", "tell"].contains(&action) {
        let repo = rid.split('/').next().unwrap_or("").to_string();
        req.put("settings", crate::store::settings::lookup::to_send(&repo, &crate::store::settings::places::yours())); req.put("from", super::check::hostname());
    }
    match super::ask(&m, "do", Some(&Value::Object(req)), 30000) {
        Err(why) => crate::fail!("{}", super::why::unanswered(&m.label, &why)),
        // `details`: where it stands there, whole, as `details` says it of a task here.
        Ok(j) if j.b("ok") && action == "details" => { let d = j.at("details").clone(); let said = serde_json::to_string_pretty(&d).unwrap_or_default(); Ok(Some((d, said))) }
        // Its answer names its task by its id there: written with its machine (`vm-a:web/1: archived`), in the words
        // and in --json's msg and id; --json says whose too (`machine`).
        Ok(mut j) if j.b("ok") => {
            let said = qualified(&m.label, &j);
            if j.b("id") { j["id"] = json!(crate::after::far::id_of(&m.label, j.s("id"))); }
            j["msg"] = json!(said); j["machine"] = json!(m.label);
            Ok(Some((j, said)))
        }
        Ok(j) if j.s("msg").starts_with("Unknown action") => crate::fail!("{} runs an older version of herdr-projects that cannot {} its task from another machine: update it there first.", m.label, if action == "pilot-approve" { "check an autopilot turn's yes for" } else { action }),
        Ok(j) => crate::fail!("{}", qualified(&m.label, &j)),
    }
}
/// A machine's answer to an action, as this one says it: the task it acted on, which its answer names (`id`), written
/// with the machine first where its words start with it (`web/1: archived` -> `vm-a:web/1: archived`, after/far.rs:
/// id_of); nothing else of its words is changed. Words that do not start with it are said after the machine's name.
pub fn qualified(label: &str, j: &Value) -> String {
    let (id, msg) = (j.s("id"), j.s("msg"));
    match msg.strip_prefix(id).filter(|rest| !id.is_empty() && !rest.starts_with(|c: char| c.is_alphanumeric() || "/_.-#".contains(c))) {
        Some(rest) => format!("{}{rest}", crate::after::far::id_of(label, id)),
        None => format!("{label}: {msg}"),
    }
}
/// The answer of this machine's door to an action on its task `id`, done or refused, with that task's id: what the
/// asking machine writes with this machine's name (`qualified`).
pub fn with_id(id: &str, r: Res<Value>) -> Res<Value> {
    let mut v = r.unwrap_or_else(|e| json!({ "ok": false, "msg": e.msg }));
    if let Some(o) = v.as_object_mut() { o.entry("id").or_insert(json!(id)); }
    Ok(v)
}
