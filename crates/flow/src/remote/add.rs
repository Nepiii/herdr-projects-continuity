//! A task added on another machine (`herdr-projects add … --on <machine>`): asked there through its door (`add`), where
//! it is added as that machine adds its own, with the asking machine's work settings carried as for a dispatch, its own
//! settings, and, when a coordinator's autopilot added it, its autopilot record (the adding machine and the
//! `autopilot.repoFileWaits` in force), which that machine enforces. A machine on an older version has no such door:
//! the add is refused, saying to update it there.
use crate::actions::filing::AddOpts;
use crate::err::Res;
use crate::json::*;

/// Asked of the machine `label`: Ok with that machine's answer (`id`, `msg`), or why not, in a sentence.
pub fn add_there(label: &str, title: &str, o: &AddOpts, delegate: bool, autopilot: Value) -> Res<Value> {
    let Some(m) = super::machines().into_iter().find(|m| m.label.eq_ignore_ascii_case(label)) else {
        let known: Vec<String> = super::machines().into_iter().map(|m| m.label).collect();
        crate::fail!("{label} is not a machine the board knows (herdr machine list, or the board.machines setting). Known: {}.", if known.is_empty() { "none".into() } else { known.join(", ") });
    };
    let own: Obj = o.settings.iter().cloned().collect();
    let mut req = json!({ "title": title, "desc": o.description, "repo": o.repo, "own": own, "delegate": delegate, "autopilot": autopilot, "by": crate::who_speaks::speaker(),
        "settings": crate::store::settings::lookup::to_send(&o.repo, &crate::store::settings::places::yours()), "from": super::check::hostname() });
    // A request of its own with a plan or its mark: a machine on an older version would add the task without them.
    let marked = !o.plan.is_empty() || o.proposition;
    if marked { req["plan"] = json!(o.plan); req["proposition"] = json!(o.proposition); }
    match super::ask(&m, if marked { "add-plan" } else { "add" }, Some(&req), 60000) {
        Err(why) => crate::fail!("{}", super::why::unanswered(&m.label, &why)),
        Ok(j) if j.b("ok") => Ok(j),
        Ok(j) if j.s("msg").starts_with("Unknown request") => crate::fail!("{} runs an older version of herdr-projects that cannot add {} from another machine: update it there first.", m.label, if marked { "a task with --plan or --proposition" } else { "a task" }),
        Ok(j) => crate::fail!("{}: {}", m.label, j.s("msg")),
    }
}
/// The door's side: the task added here, for the machine that asked.
pub fn door(req: &Value) -> Res<Value> {
    let repo = req.t("repo");
    let here = crate::store::repos::folder_for(&repo, &crate::store::files::user_home())?;
    let own: Vec<(String, Value)> = req.at("own").as_object().cloned().unwrap_or_default().into_iter().collect();
    crate::limits::budget::settings(own.iter().map(|(n, _)| n.as_str()))?;
    let t = crate::actions::filing::add(&here, req.s("title"), AddOpts { description: req.t("desc"), repo, settings: own, plan: req.t("plan"), proposition: req.b("proposition"), carried: req.o("settings").cloned().unwrap_or_default(), ..Default::default() })?;
    let id = t.t("id");
    super::carried_with(&id, req)?;
    if req.at("autopilot").is_object() {
        let mut rec = req.o("autopilot").cloned().unwrap_or_default();
        rec.put("machine", req.t("from").chars().take(64).collect::<String>());
        crate::store::tasks::set(&id, json!({ "autopilot": rec }))?;
    }
    let started = if req.b("delegate") { crate::actions::start::delegate(&id, vec![])?; ", an agent is on it" } else { "" };
    Ok(json!({ "ok": true, "id": id, "msg": format!("{id}: added on {}{started}", super::check::hostname()) }))
}
