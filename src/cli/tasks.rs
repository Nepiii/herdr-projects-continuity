//! The commands on tasks and settings: each returns what --json prints and what a person reads.
use super::flags::{pick_choices, Args};
use super::{caller, context_folder};
use crate::actions::{archive, archive_done, archive_project, choices, filing, finish_line, settings::{settings_command, Where}, start, talk};
use crate::board::keys::key_name;
use crate::err::Res;
use crate::flow::live::board;
use crate::herdr::cli::current_socket;
use crate::json::*;
use crate::research::is_research;
use crate::shown::queue::{queued, tag as queue_tag, words as queue_words};
use crate::store::{keys::{repo_keys, say_id}, reviews::{current_review, review_round}, tasks::find, titles::title_note};

/// One task of `list`: named by its key (`HSW-134`, another machine's `vm-b:HSW-134`), in a column of its own. What
/// another machine's task waits for is said by its note, as it sent it.
fn line(t: &Obj, named: &str, far: bool) -> String {
    let todo = if far { String::new() } else { crate::after::todo_line(t) };
    format!("{:<9} {:<8}{}{}  {}{}{}{}", named, t.t("state"), if t.b("kind") { format!(" {}", t.s("kind")) } else { String::new() }, if t.b("shownApp") { format!(" [{}]", t.s("shownApp")) } else { String::new() },
        t.s("title"), if t.b("chatOnly") { " [chat]" } else if t.b("research") { " [research]" } else { "" }, if queued(t) { format!("  · {}", queue_words(t)) } else if !todo.is_empty() { format!("  · {todo}") } else if t.b("note") { format!("  · {}", t.s("note")) } else { String::new() }, if t.b("archivedAt") { "  (archived)" } else { "" })
}
fn brief(t: &Obj) -> Value {
    let mut o = obj(json!({ "id": t.at("id"), "state": t.at("state"), "kind": t.at("kind"), "app": t.at("shownApp"), "title": t.at("title"), "msg": t.at("note"), "stage": t.at("stage"), "progress": t.at("progress"), "eta": t.at("eta") }));
    if t.b("pr") { o.put("pr", t.at("pr").clone()); }
    if t.b("research") { o.put("research", t.at("research").clone()); }
    if t.b("chatOnly") { o.put("chat", true); }
    if !queue_tag(t).is_empty() { o.put("queue", t.i("queuePlace")); } // its place in the queue for a free slot: 1 gets the next
    if t.b("archivedAt") { o.put("archivedAt", t.at("archivedAt").clone()); }
    if let Some(rv) = current_review(t) { o.put("review", rv.clone()); }
    if review_round(t) > 0 { o.put("reviewRound", review_round(t)); }
    o.retain(|k, v| !v.is_null() && !(k == "app" && *v == json!("")));
    Value::Object(o)
}
fn shown_of(id: &str) -> Value { board(true).into_iter().find(|t| t.s("id") == id).map(|t| brief(&t)).unwrap_or(Value::Null) }

pub fn command(cmd: &str, a: &Args) -> Res<(Value, String)> {
    crate::remote::seen::start(); // the machines it reads, for what it prints (remote/seen.rs)
    // A reading's task, here or on another machine (cli/named.rs).
    let (pos, flags, found) = super::named::named(cmd, a)?;
    let (pos, flags) = (&pos, &flags);
    let need = |n: usize, what: &str| -> Res<String> { match pos.get(n).filter(|s| !s.is_empty()) { Some(s) => Ok(s.clone()), None => crate::fail!("{cmd} needs {what}. Try: herdr-projects help") } };
    let rest = |n: usize| pos.iter().skip(n).cloned().collect::<Vec<_>>().join(" ");
    let flag = |k: &str| flags.get(k).filter(|v| !matches!(v, Value::Bool(_))).map(text);
    let here = context_folder();
    let said = |r: finish_line_said::Said| (shown_of(r.task.s("id")), r.msg);
    // Who runs it decides what is allowed (autopilot/allow.rs): Some, a coordinator's autopilot turn.
    let me = caller();
    let pilot = crate::autopilot::allow::guard(cmd, pos, flags, me.as_ref().map(|(t, r)| (t, *r)))?;
    let set = pos.get(1).filter(|_| ["set", "unset"].contains(&cmd)).map(String::as_str);
    crate::limits::budget::settings(set.into_iter().chain(flags.keys().map(String::as_str)))?;
    // Another machine's task (`vm-b:web/7`): the action is that machine's (remote/act.rs).
    if let Some((f, m)) = found.as_ref().and_then(|f| f.machine.as_ref().map(|m| (f, m))) {
        let (v, said) = crate::remote::resolve::read_there(cmd, m, &f.id).map_err(|e| crate::remote::resolve::with_lines(e, &f.silent))?;
        return Ok(crate::remote::resolve::with_silent(v, said, &f.silent));
    }
    if let Some(out) = crate::remote::act::far_command(cmd, pos, flags, pilot.is_some())? { if let Some(co) = &pilot { crate::autopilot::allow::note(co, cmd, pos); } return Ok(out); }
    let changes_wait = ["approve", "again", "archive", "delegate", "finish", "fix", "merge-then", "pick", "reopen", "report", "retry", "review", "start", "stop", "tell"];
    let _actor = changes_wait.contains(&cmd).then(|| crate::who_speaks::resolution(crate::who_speaks::speaker()));
    let out = match cmd {
        "add" | "new" => {
            let pr = taken_over(a, &here, pilot.is_some())?;
            let title = match &pr { Some(p) => p.t("title"), None => { need(1, "a title")?; rest(1) } };
            let (settings, research) = pick_choices(flags); // the task's own from the start, an agent on it or not
            let from = me.as_ref().map(|c| c.0.t("id")).unwrap_or_default();
            if flags.has("plan") && flag("plan").is_none_or(|p| p.is_empty()) { crate::fail!("--plan needs a path: a file of the repo, or an absolute path. Nothing was added."); }
            // What it is to wait for is checked before it is added: a refused --after adds nothing.
            let after = flag("after").map(|r| crate::after::checked(None, &crate::after::refs_of(&r))).transpose()?;
            let opts = filing::AddOpts { description: flag("desc").or_else(|| flag("description")).unwrap_or_default(), repo: flag("repo").unwrap_or_default(), research, settings, from, plan: flag("plan").unwrap_or_default(), proposition: flags.b("proposition"), ..Default::default() };
            let opts = match &pr { Some(p) => filing::AddOpts { description: p.t("body"), ..opts }, None => opts };
            // On another machine the board knows (remote/add.rs); in an autopilot turn within its limits (autopilot/add.rs).
            if let Some(on) = flag("on") { return add_on(&on, &title, opts, flags.b("delegate"), pilot.as_ref()); }
            // In an autopilot turn: within its limits, and started at once by `autopilot.startAtOnce` (autopilot/add.rs).
            let (t, start, dropped) = match &pilot {
                Some(co) => { let a = crate::autopilot::add::add(co, &here, &title, opts, after.as_deref().unwrap_or(&[]), flags.b("delegate"))?; (a.task, a.start, crate::autopilot::add::dropped_words(&a.dropped)) }
                None => (filing::add(&here, &title, opts)?, false, String::new()),
            };
            // Added from a coordinator's pane, in any turn: its own, which its autopilot's `added` never wakes it for.
            if let (None, Some(co)) = (&pilot, crate::autopilot::turn::caller()) { crate::store::tasks::set(t.s("id"), json!({ "coordinator": co.settings_key(), "coordinatorSocket": co.socket }))?; }
            // Added by the Coordinator from a message the human sent with the start key: delegated here, flag or no flag.
            let mut tab = false;
            if !flags.b("delegate") && !crate::util::env_set("HERDR_PLUGIN_ID") { if let Some(p) = crate::util::env_val("HERDR_PANE_ID") { tab = crate::coordinator::requests::tab_turn(&p, &current_socket()); } }
            let after = after.filter(|d| !d.is_empty());
            if let Some(d) = &after { crate::store::tasks::patch(t.s("id"), |t| crate::after::corrected::link(t, d))?; }
            if let Some(p) = &pr { crate::store::tasks::patch(t.s("id"), |t| crate::from_pr::mark(t, p))?; }
            let on = if pr.is_some() { start::delegate(t.s("id"), vec![])?; format!(", the board takes {} through", pr.as_ref().unwrap().s("url")) } else if flags.b("delegate") || tab || start {
                let d = start::delegate(t.s("id"), vec![])?;
                let how = crate::after::waiting_words(&d).map(|w| format!(", it {w}")).unwrap_or_else(|| ", an agent is on it".into());
                format!("{how}{}", if tab { format!(" (the message was sent with {})", key_name("delegate")) } else { String::new() })
            } else if let Some(d) = &after { format!(", it will wait for {} to be done once it is delegated", crate::after::names(d)) } else { String::new() };
            (shown_of(t.s("id")), format!("{}: added{}{on}{}{dropped}", t.s("id"), if crate::chat_only::is_chat(&t) { " as chat only" } else if is_research(&t) { " as research only" } else { "" }, title_note(&title)))
        }
        "list" | "ls" if flags.b("pinned") => { let keys = repo_keys(); super::pins::list(board(true), &|t| line(t, &say_id(t.s("id"), &keys), false), &brief) }
        "list" | "ls" => {
            let (v, text) = super::list::list(board(true), a, &line, &brief);
            // In an autopilot turn, its history too: the board is its only memory (autopilot/history.rs).
            match &pilot { Some(co) => crate::autopilot::history::with_history(co, v, text), None => (v, text) }
        }
        // Suggested tasks were taken out of the board. An agent started before that is told so in a plain sentence.
        "suggest" | "suggestions" | "accept" | "dismiss" => crate::fail!("There is no \"{cmd}\" command any more: suggested tasks were removed from the board. Mention work you came across outside your task in a short \"Also noticed\" list in your closing note or your report, and carry on with your own task."),
        "choix" => super::choix::command(pos, me.is_some())?,
        "report" => {
            let who = me.clone();
            let me = who.clone().filter(|c| c.1 == "agent").map(|c| c.0);
            let state = flag("state").unwrap_or_default();
            let motif = flags.get("motif").map(text);
            if pos.get(1).is_none() && flags.b("title") && me.is_none() {
                if state == "blocked" {
                    crate::actions::motifs::refuse(None, &state, motif.as_deref())?;
                    crate::fail!("report --state blocked needs an id.");
                }
                let title = flag("title").unwrap_or_default();
                let t = filing::add(&here, &title, filing::AddOpts { description: flag("msg").or_else(|| flag("desc")).unwrap_or_default(), repo: flag("repo").unwrap_or_default(), ..Default::default() })?;
                return Ok((shown_of(t.s("id")), format!("{}: added{}", t.s("id"), title_note(&title))));
            }
            let id = pos.get(1).cloned().or_else(|| me.as_ref().map(|m| m.t("id"))).ok_or_else(|| crate::err::Error::from("report needs an id, or --title to add a new task."))?;
            let target = find(&id)?;
            // Run from the task's own agent's or reviewer's pane: it may not mark its own task done (filing.rs).
            let own = who.filter(|c| c.0.s("id") == target.s("id")).map(|c| c.1).unwrap_or("");
            let mine = own == "agent";
            // A choice it took (actions/choices.rs): no state, so nothing else goes with it.
            let parts = ["question", "option", "pourquoi", "preuve", "commit"];
            if flags.b("choix") {
                if let Some(k) = flags.keys().find(|k| !parts.contains(&k.as_str()) && !["choix", "json"].contains(&k.as_str())) { crate::fail!("--{k} does not go with --choix: a choice is no state, and the task goes on as it was."); }
                let of = |k: &str| flag(k).unwrap_or_default();
                let (t, said) = choices::note(target.s("id"), choices::Choice { question: of("question"), option: of("option"), pourquoi: of("pourquoi"), preuve: of("preuve"), commit: flags.get("commit").map(|_| of("commit")), own })?;
                return Ok((shown_of(t.s("id")), said));
            }
            if let Some(k) = parts.iter().find(|k| flags.has(k) && !(state == "blocked" && ["question", "pourquoi"].contains(k))) { crate::fail!("--{k} goes with --choix: report {} --choix …", target.s("id")); }
            let question = if state == "blocked" {
                if flags.has("motif") || !flags.has("question") {
                    crate::actions::motifs::refuse(Some(&target), &state, motif.as_deref())?;
                }
                let suggestion = flags.has("suggest").then(|| flags.s("suggest"));
                Some(crate::actions::blocked::Question::with_suggestion(flags.s("question"), suggestion, flags.arr("pourquoi"))?)
            } else { None };
            let (t, recommendation) = filing::report_with_answer(target.s("id"), filing::Report { state, question, kind: flag("kind").unwrap_or_default(), motif, msg: flag("msg").unwrap_or_default(), suggest: flag("suggest").unwrap_or_default(), title: flag("title").unwrap_or_default(), progress: flags.get("progress").cloned(), eta: flags.get("eta").cloned(), own })?;
            if let Some(recommendation) = recommendation {
                let mut result = shown_of(t.s("id"));
                result["automaticRecommendation"] = json!(recommendation);
                let message = format!("Applique ta recommandation et note-la dans ton rapport\n{recommendation}");
                result["response"] = json!(message);
                return Ok((result, message));
            }
            let what = [flag("title").map(|_| "title".to_string()), flag("state")].into_iter().flatten().collect::<Vec<_>>().join(", ");
            let text = if mine && flag("state").as_deref() == Some("blocked") { format!("Reported: you are waiting, not finished, so no check and no review follow this stop. Stop now; {} arrives as your next message.", if t.s("kind") == "other" { "their reply" } else { "the human's answer" }) }
                else if mine && flag("state").as_deref() == Some("dropped") { "Reported: your work ends with nothing to do. The task is done, with no check and no review. Stop now; a later message from the human starts it again.".to_string() }
                else if mine && flag("state").as_deref() == Some("ready") { "Reported: your work is finished. Stop now: once you are at rest the board checks it, reviews it and merges it. If you go on working after this, report again when you stop (ready, or blocked).".to_string() }
                else { format!("{}: updated{}{}", t.s("id"), if what.is_empty() { String::new() } else { format!(" ({what})") }, flag("title").map(|x| title_note(&x)).unwrap_or_default()) };
            (shown_of(t.s("id")), text)
        }
        "describe" => { let t = filing::describe(&need(1, "an id")?, &rest(2))?; (shown_of(t.s("id")), format!("{}: updated (description)", t.s("id"))) }
        "rename" => { let t = filing::rename(&need(1, "an id")?, &rest(2))?; (shown_of(t.s("id")), format!("{}: updated (title)", t.s("id"))) }
        "delegate" => {
            let (mut settings, research) = pick_choices(flags);
            if let Some(r) = research { settings.push(("research.only".into(), json!(r))); }
            let wait = crate::after::Wait { after: flag("after").map(|r| crate::after::refs_of(&r)), now: flags.b("now"), fresh: flags.b("fresh") };
            let t = start::delegate_with(&need(1, "an id")?, settings, wait)?;
            let how = if let Some(w) = crate::after::waiting_words(&t) { format!("delegated, it {w}") }
                else if t.s("stage") == "attempts" { format!("started, {} attempts at once ({})", t.arr("attempts").len(), t.arr("attempts").iter().map(|x| format!("{} {}", x.s("letter"), x.s("agent"))).collect::<Vec<_>>().join(", ")) }
                else if t.s("stage") == "queued" { format!("started, {}", queue_words(&crate::flow::live::saved(&t))) } else { "started, an agent is on it".into() };
            (shown_of(t.s("id")), format!("{}: {how}", t.s("id")))
        }
        "after" => {
            let refs = if flags.b("clear") { Some(vec![]) } else if pos.len() > 2 { Some(crate::after::refs_of(&rest(2))) } else { None };
            let (t, msg) = crate::after::change::change(&need(1, "an id")?, refs)?;
            (shown_of(t.s("id")), msg)
        }
        "tell" => { let id = need(1, "an id")?; need(2, "the text")?; said(talk::reply(&id, &rest(2), crate::who_speaks::speaker())?) }
        "stop" => { let s = talk::stop(&need(1, "an id")?)?; (shown_of(s.task.s("id")), talk::stopped(&format!("{}: stopped", s.task.s("id")), &s.msg)) }
        "start" => { let t = filing::start_human(&need(1, "an id")?)?; (shown_of(t.s("id")), format!("{}: in progress", t.s("id"))) }
        "pick" => said(crate::attempts::settle::pick(&need(1, "an id")?, &pos.get(2).cloned().unwrap_or_default())?),
        "approve" => said(finish_line::approve_with(&need(1, "an id")?, None, flags.at("anyway") == &json!(true), flags.s("why"))?),
        "review" => said(finish_line::send_review(&need(1, "an id")?)?),
        "retry" if flags.b("fresh") => said(crate::actions::fresh::retry_fresh(&need(1, "an id")?)?), // a new conversation (actions/fresh.rs)
        "retry" => said(finish_line::send_error_noted(&need(1, "an id")?, &rest(2))?),
        // A task whose after-merge step failed or waits for your OK: it runs again (land/then/again.rs).
        "merge-then" => said(crate::land::then::again::merge_then(&need(1, "an id")?)?),
        "fix" => said(finish_line::send_failure(&need(1, "an id")?)?),
        "finish" => said(finish_line::finish_anyway(&need(1, "an id")?)?),
        "details" => { let mut d = tidy(finish_line::details(&need(1, "an id")?)?); crate::task_plan::with_plan(&mut d); if pilot.is_some() { crate::autopilot::history::with_note(&mut d); } let s = serde_json::to_string_pretty(&d).unwrap_or_default(); (d, s) }
        // A task, a machine or a project, here or on another machine (cli/pins.rs).
        "pin" | "unpin" => super::pins::command(cmd, pos, flags, &shown_of)?,
        // A round of work is over: every done task of a repo (or of every repo) in one go.
        "archive" if flags.b("done") => {
            if pos.len() > 1 { crate::fail!("archive --done takes no id: it archives every done task (of --repo NAME). Try: herdr-projects help"); }
            if flags.has("repo") && flag("repo").is_none() { crate::fail!("--repo needs a repo's name: herdr-projects archive --done --repo NAME"); }
            if flags.has("on") { crate::fail!("--on goes with a whole project: herdr-projects archive --repo NAME --on MACHINE"); }
            let r = archive_done::archive_done(flag("repo").as_deref())?;
            (r.json(), r.said)
        }
        // A whole project, with its tasks: put away, and brought back as it was.
        "archive" | "restore" | "unarchive" if flags.has("repo") => {
            if pos.len() > 1 { crate::fail!("{cmd} --repo NAME takes no id: it {cmd}s the whole project. Try: herdr-projects help"); }
            let Some(repo) = flag("repo") else { crate::fail!("--repo needs a repo's name: herdr-projects {cmd} --repo NAME") };
            // Another machine's project: done there, by that machine itself (remote/projects.rs).
            if flags.has("on") && flag("on").is_none() { crate::fail!("--on needs a machine's name: herdr-projects {cmd} --repo NAME --on MACHINE"); }
            if let Some(on) = flag("on").filter(|on| !crate::after::circle::is_me(on)) { return crate::remote::projects::command(&on, cmd == "archive", &repo); }
            let (said, ids) = if cmd == "archive" { archive_project::archive_project(&repo)? } else { archive_project::restore_project(&repo)? };
            let mut out = obj(json!({ "repo": repo })); out.put(if cmd == "archive" { "archived" } else { "restored" }, ids);
            (Value::Object(out), said)
        }
        "archive" | "restore" | "unarchive" if flags.has("on") => crate::fail!("--on goes with a whole project: herdr-projects {cmd} --repo NAME --on MACHINE"),
        "archive" => { let t = archive::archive(&need(1, "an id")?)?; (shown_of(t.s("id")), format!("{}: archived", t.s("id"))) }
        "restore" | "unarchive" => { let t = archive::restore(&need(1, "an id")?)?; (shown_of(t.s("id")), format!("{}: restored", t.s("id"))) }
        "clear" => {
            let (id, kept, ends) = archive::clear(&need(1, "an id")?)?;
            let text = if kept.is_empty() { format!("{id}: removed") } else { format!("{id}: removed. Kept, so no work is lost: {}", kept.join(", ")) };
            (json!({ "id": id, "kept": kept, "stillRunning": ends.left }), crate::leftovers::then_say(&text, &ends.said()))
        }
        "set" | "unset" | "show" => {
            let coord = if flags.b("main-coordinator") { Some("main".to_string()) } else if flags.b("machine-coordinator") { Some("machine".into()) } else { flag("project-coordinator").map(|r| format!("project:{r}")) };
            if flags.has("project-coordinator") && coord.is_none() { crate::fail!("--project-coordinator needs a repo's name: herdr-projects {cmd} <name> --project-coordinator <repo>"); }
            let w = Where { task: flag("task"), repo: flag("repo"), automation: flag("automation"), coord };
            settings_command(cmd, pos, &w, if pos.len() > 2 { Some(json!(rest(2))) } else { None })?
        }
        "models" => crate::agents::models::say::models_command(&pos.get(1).cloned().unwrap_or_default())?,
        "automations" | "automation" => crate::automations::command::automations_command(&pos[1..], flags, &here)?,
        "coordinator" => coordinator(a, &here, me.as_ref())?,
        "autopilot" => crate::autopilot::command::autopilot_command(&pos[1..], flags)?,
        "sweep" => { let r = crate::leftovers::sweep::sweep_with(flags.b("dry")); let s = crate::leftovers::sweep::say(&r); (r, s) }
        "machines" => { let r = crate::remote::check::check(20000); let s = crate::remote::check::say(&r); (r, s) }
        "voice" => crate::calls::command::main(&pos[1..]),
        "web-ui" => { let r = crate::webui::command::main(&pos[1..]); if !r.b("ok") { crate::fail!("{}", r.s("msg")); } let m = r.t("msg"); (r, m) }
        "remove-extras" => {
            let web = crate::extras::remove_web_ui();
            let mut r = obj(crate::extras::remove_extras());
            r.put("webUi", web.at("n").clone());
            let text = format!("Removed: the how-to files{}. The how-to is not written again and the key question will not be asked again.{}", if r.b("blocks") { " and the plugin's blocks in herdr's config (a backup is beside it)" } else { "" },
                if web.b("n") || !web.b("ok") { format!(" {}", web.s("msg")) } else { String::new() });
            (Value::Object(r), text)
        }
        // A task under way: its space opened and an exited agent started again. A finished one (done, dropped,
        // archived): its window and its conversation again, as a chat (delegate/reopen_done.rs).
        "reopen" => { let r = crate::delegate::reopen_done::reopen(&need(1, "an id")?, flag("session").as_deref())?; (json!({ "pane": r.pane.at("pane_id"), "hasAgent": r.has_agent, "session": r.task.at("session") }), r.said) }
        "housekeep" => { crate::housekeeping::housekeeping(&current_socket(), if flags.b("pr") { crate::housekeeping::Force::Pr } else { crate::housekeeping::Force::Yes }); (json!({ "ok": true }), "ok".into()) }
        _ => crate::fail!("Unknown command \"{cmd}\". Try: herdr-projects help"),
    };
    if changes_wait.contains(&cmd) && cmd != "report" { if let Some(t) = pos.get(1).and_then(|i| crate::store::tasks::find(i).ok()) { crate::autopilot::stuck_once::acted(t.s("id")); } } // autopilot/stuck_once.rs
    if let Some(co) = &pilot { crate::autopilot::allow::note(co, cmd, pos); }
    Ok(out)
}
mod finish_line_said { pub use crate::actions::shared::Said; }
/// `add --from-pr`: the pull request it names, read and refused before anything is added (from_pr.rs).
fn taken_over(a: &Args, here: &std::path::Path, pilot: bool) -> Res<Option<Obj>> {
    let Some(n) = a.flags.get("from-pr") else { return Ok(None) };
    if pilot { crate::refuse!("Refused in an autopilot wake: add --from-pr. Nothing was added."); }
    if a.pos.len() > 1 || a.flags.keys().any(|k| !["from-pr", "repo", "plan", "json"].contains(&k.as_str())) { crate::fail!("--from-pr takes only --repo and --plan. Nothing was added."); }
    let repo = a.flags.get("repo").map(text).unwrap_or_default();
    crate::from_pr::read(&crate::store::repos::folder_for(&repo, here)?, &text(n)).map(Some)
}
fn add_on(on: &str, title: &str, mut o: crate::actions::filing::AddOpts, delegate: bool, pilot: Option<&crate::coordinator::co::Co>) -> Res<(Value, String)> {
    if let Some(r) = o.research { o.settings.push(("research.only".into(), json!(r))); }
    let (j, dropped) = match pilot {
        Some(co) => crate::autopilot::add::add_far(co, on, title, o, delegate)?,
        None => (crate::remote::add::add_there(on, title, &o, delegate, Value::Null)?, vec![]),
    };
    let said = format!("{}{}", j.s("msg"), crate::autopilot::add::dropped_words(&dropped));
    Ok((j, said))
}

fn coordinator(a: &Args, here: &std::path::Path, me: Option<&(Obj, &str)>) -> Res<(Value, String)> {
    use crate::coordinator::{arrive, look, requests as r, state, who};
    let flag = |k: &str| a.flags.get(k).map(text).unwrap_or_default();
    // Which one: the top-level Coordinator, this machine's (--machine), or a repo's (--project <repo>).
    let socket = if a.flags.b("project") { let repo = flag("project"); crate::coordinator::co::Co::project(&current_socket(), &crate::store::repos::known_repos().keys().find(|k| k.to_lowercase() == repo.to_lowercase()).cloned().unwrap_or(repo)).key() }
        else if a.flags.b("machine") { crate::coordinator::co::Co::machine(&current_socket()).key() } else { current_socket() };
    let name = crate::coordinator::co::Co::from(&socket).name();
    let what = a.pos.get(1).map(|s| s.as_str()).unwrap_or("status");
    let rest = a.pos.iter().skip(2).cloned().collect::<Vec<_>>().join(" ");
    let mut told = String::new();
    match what {
        "where" => return Ok((json!({ "where": state::get(&socket).map(|c| c.at("where").clone()).unwrap_or(json!([])) }), r::where_text(&socket))),
        // From a task's agent or reviewer: the turn it starts is marked with who sent it (autopilot/turn.rs).
        "tell" => { if rest.is_empty() { crate::fail!("coordinator needs the text. Try: herdr-projects help"); } let c = r::send_as(here, &rest, a.flags.b("delegate"), "", &socket, me.map(|(t, role)| json!({ "task": t.s("id"), "role": role })).unwrap_or(Value::Null))?;
            told = arrive::told(&socket.as_str().into(), &c, arrive::TELL_MS)?; }
        // Its pane in front, started first when it is not running, with nothing said to it (look.rs: go_in).
        "open" if a.flags.s("project").trim().is_empty() => crate::fail!("coordinator open needs a repo's name: herdr-projects coordinator --project <repo> open"),
        "open" => { look::go_in(&socket, 30000)?; }
        "restart" => { r::restart(&socket)?; }
        "new" | "fresh" => { r::fresh(who::pick_of(&flag("agent"), &flag("effort"))?, &socket)?; }
        "stop" => { r::stop(&socket)?; }
        "status" => {}
        _ => crate::fail!("coordinator takes: tell <text>, open, where, restart, new, stop. Try: herdr-projects help"),
    }
    let s = look::summary(&socket);
    // What was sent and has not arrived, for whoever sent it.
    let waits: String = strings(s.at("waiting")).iter().map(|w| format!("\nnot arrived yet: \"{}\"", crate::store::tasks::one_line(w, 100))).collect();
    let text = match what {
        "tell" => told, // `sent` only once it arrived (coordinator/arrive.rs)
        "open" => format!("the {name} is in front"),
        "restart" => format!("the {name} is restarting, in the same conversation"),
        "new" | "fresh" => format!("a new {name} is starting"),
        "stop" if crate::autopilot::record::is_on(&crate::coordinator::co::Co::from(&socket)) => format!("the {name} is stopped, but its autopilot is still on: its next wake starts it again. {} on its row turns autopilot off (herdr-projects autopilot off).", key_name("stop")),
        "stop" => format!("the {name} is stopped; the next message starts it again"),
        _ => format!("{name}: {} · {}{} · default: {}{}{}", s.s("state"),
            [s.t("agent"), if s.b("model") { s.t("model") } else { "default model".into() }, if s.b("effort") { s.t("effort") } else { "default effort".into() }].join(" · "),
            if s.b("oneOff") { " (for this one only)" } else { "" }, s.s("default"), if s.b("error") { format!("\n{}", s.s("error")) } else { String::new() } + &waits, if s.b("said") { format!("\n\n{}", s.s("said")) } else { String::new() }),
    };
    Ok((s, text))
}
