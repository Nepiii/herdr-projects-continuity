//! A task of another machine acted on from the command line, named by its machine first (`tell vm-b:web/7 <text>`) or
//! found there (remote/resolve.rs):
//! the action goes to that machine's door (`do`), as the board's keys send it there, and its answer is the command's.
//! So a coordinator (its autopilot too) looks after the tasks it added on another machine as it does its own: `details`
//! reads there what its agent asks or why it failed.
use crate::err::Res;
use crate::json::*;

/// The commands that reach another machine's task, and the door's action for each.
pub const ACTIONS: [(&str, &str); 10] = [("tell", "tell"), ("retry", "retry"), ("stop", "stop"), ("archive", "archive"), ("restore", "restore"), ("unarchive", "restore"), ("approve", "approve"), ("delegate", "delegate"), ("details", "details"), ("show", "show")];
/// Some: the command named another machine's task (`found`, remote/resolve.rs), and this is what that machine answered.
/// A command that cannot reach another machine's task is refused, naming it whole.
/// `by_autopilot`: it runs in an autopilot turn, and that machine holds its yes to the rules of one (remote.rs: door).
pub fn far_command(cmd: &str, found: &super::resolve::Found, pos: &[String], flags: &Obj, by_autopilot: bool) -> Res<Option<(Value, String)>> {
    let Some(m) = &found.machine else { return Ok(None) };
    let Some((_, action)) = ACTIONS.iter().find(|(c, _)| *c == cmd) else { crate::fail!("{} is a task of {}: {cmd} works on this machine's tasks only. Nothing was done.", found.full(), m.label) };
    // Only what the request carries: any other flag (`--after`, `--now`, a setting) would be dropped on the way.
    let carried: &[&str] = match *action { "approve" => &["json", "anyway"], "show" => &["json", "task"], _ => &["json"] };
    if let Some(k) = flags.keys().find(|k| !carried.contains(&k.as_str())) { crate::fail!("--{k} does not go with another machine's task ({}): {cmd} it there, on {}. Nothing was done.", found.full(), m.label); }
    let rid = found.id.as_str();
    let text = pos.iter().skip(2).cloned().collect::<Vec<_>>().join(" ");
    // An autopilot turn's yes is an action of its own there, `pilot-approve`, which only a machine that checks it knows:
    // one that does not answers that it has no such action, and nothing is approved.
    let action = if *action == "approve" && by_autopilot { "pilot-approve" } else { *action };
    let mut req = obj(json!({ "action": action, "id": rid, "text": text, "anyway": flags.b("anyway"), "autopilot": by_autopilot, "by": crate::who_speaks::speaker() }));
    if ["delegate", "tell"].contains(&action) {
        let repo = rid.split('/').next().unwrap_or("").to_string();
        req.put("settings", crate::store::settings::lookup::to_send(&repo, &crate::store::settings::places::yours())); req.put("from", super::check::hostname());
    }
    let label = &m.label;
    // Its answer as this machine shows it: every id it holds said with its machine (remote/far_ids.rs).
    let answer = super::ask(m, "do", Some(&Value::Object(req)), 30000).map(|j| super::far_ids::qualify_value(label, &j));
    match answer {
        Err(why) => crate::fail!("{}", super::why::unanswered(label, &why)),
        // `details`: where it stands there, whole, as `details` says it of a task here; `show`: its settings there.
        Ok(j) if j.b("ok") && action == "details" => { let d = j.at("details").clone(); let said = serde_json::to_string_pretty(&d).unwrap_or_default(); Ok(Some((d, said))) }
        Ok(j) if j.b("ok") && action == "show" => Ok(Some((j.at("show").clone(), j.t("msg")))),
        Ok(j) if j.b("ok") => { let said = if j.s("msg").contains(&format!("{label}:")) { j.t("msg") } else { format!("{label}: {}", j.s("msg")) }; Ok(Some((j, said))) }
        Ok(j) if j.s("msg").starts_with("Unknown action") => crate::fail!("{label} runs an older version of herdr-projects that cannot {} its task from another machine: update it there first.", if action == "pilot-approve" { "check an autopilot turn's yes for" } else { action }),
        Ok(j) => crate::fail!("{label}: {}", j.s("msg")),
    }
}
