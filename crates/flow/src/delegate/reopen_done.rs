//! Reopening a finished task in its own conversation (`herdr-projects reopen <id>`): a task that is done or dropped,
//! archived or not, or archived before it was through, gets a window again, its agent's last conversation resumed in it (the same id, its history on
//! screen), in the folder that conversation ran in, made again from the repo when the clean-up removed it. It is then a chat: every
//! finished answer of its agent rests (chat_rest.rs), nothing is checked, reviewed, pushed or merged, and `finish` puts the task back
//! as it stood (finish/chat_only.rs). A task still under way, not archived, is reopened as going into it is (jobs.rs:
//! `reopen`). Only the task's own conversation is taken: one started for it by the board, its line naming it.
//! docs/reopen.md.
use super::jobs::link_pane;
use super::start_agent_as;
use crate::agents::{adapter, kinds};
use crate::clock::now;
use crate::err::{Error, Res};
use crate::flow;
use crate::json::*;
use crate::runner::{runner_alive, Guard};
use crate::store::repos::{can_worktree, cwd_of, folder_of, git_ok, git_out};
use crate::store::settings::{lookup::setting, values::list_of};
use crate::store::tasks::{find, get, update_wait, Change, Task};
use std::path::{Path, PathBuf};

/// What the first version of `reopen` kept (no stage: it reopened only done tasks), for a chat it opened.
pub const KEPT_FIRST: [&str; 7] = ["msg", "kind", "summary", "chatRun", "researchRun", "archivedAt", "said"];
/// What a reopened task had before, put back when the chat ends (its conversation and its folder, `GOES_ON`, only for
/// one archived before it was through: its work goes on in them).
pub const KEPT: [&str; 23] = ["worktree", "review", "requireApproval", "stage", "msg", "kind", "since", "summary", "chatRun", "researchRun", "researchOpen", "archivedAt", "tidy", "said", "turnOpen", "turnBy", "armedAt", "expectedWake", "failure", "mergeIntent", "session", "resumedFrom", "transcript"];
pub const GOES_ON: [&str; 4] = ["session", "resumedFrom", "transcript", "worktree"];
/// The row of a reopened task until its agent's first stop.
pub const WAITS: &str = "Reopened in its conversation: your turn";

/// What `reopen` did: the task's pane, whether its agent is in it, and the line that says so.
pub struct Reopened { pub pane: Value, pub has_agent: bool, pub task: Task, pub said: String }

/// A task `reopen` gives a window and its conversation again as a chat, instead of only going into it: done (merged,
/// ended with nothing to merge, or dropped), archived or not, or archived before it was through.
pub fn finished(t: &Task) -> bool { t.s("stage") == "done" || t.b("archivedAt") }

/// One reopening of a task at a time: a second one asked meanwhile waits, then finds it reopened and only opens it.
pub fn reopen(id: &str, session: Option<&str>) -> Res<Reopened> {
    let cid = find(id)?.t("id");
    crate::store::files::with_lock_wait(&format!("reopen:{cid}"), 120000, || reopen_one(&cid, session))
}
fn reopen_one(id: &str, session: Option<&str>) -> Res<Reopened> {
    let cur = find(id)?;
    let cid = cur.t("id");
    // A chat already: reopened (a second request that waited for the first, or archived since), or a chat-only task
    // archived in the middle of it. Its window only, out of the archive, in the conversation it has: `finish` ends it.
    let again = cur.at("reopened").is_object();
    let chat = again || (cur.b("archivedAt") && cur.s("stage") != "done" && crate::chat_only::is_chat(&cur));
    if chat && session.is_some_and(|s| s != cur.s("session")) { crate::fail!("{cid} is already {} in its conversation {}. End that chat first: herdr-projects finish {cid}.", if again { "reopened" } else { "a chat" }, cur.s("session")); }
    if chat || !finished(&cur) {
        if session.is_some() && !chat { crate::fail!("{cid} is not finished ({}): --session goes only with a task that is done, dropped or archived.", cur.s("stage")); }
        if cur.b("archivedAt") { crate::actions::archive::restore(&cid)?; }
        let (pane, has_agent, task) = super::jobs::reopen(&cid, true)?;
        let said = format!("{cid}: its space is open{}", if has_agent { "" } else { ", no agent in it" });
        return Ok(Reopened { pane, has_agent, task, said });
    }
    if runner_alive(&cur) { return Err(Error::busy(format!("{cid} is cleaning up after it finished. Try again in a moment."))); }
    if !cur.b("startedAgentAt") && session.is_none() { crate::fail!("No agent has been on {cid} yet: it has no conversation to reopen. Delegate it."); }
    flow::live::assert_here(&cur)?; // its socket stays after the clean-up, which only takes its pane
    let kind = cur.t("agent");
    let session = session.map(String::from).unwrap_or_else(|| cur.t("session"));
    if session.is_empty() { crate::fail!("{cid} has no conversation the board knows of. Name it: herdr-projects reopen {cid} --session <its id>."); }
    if adapter::resume_args(&kind, "x").is_empty() { crate::fail!("{kind} cannot be started again in a conversation it had: {cid} cannot be reopened in its own."); }
    let file = adapter::transcript(&kind, &session, &cwd_of(&cur));
    if file.is_none() && kinds::kind(&kind).map(|k| k.reads_turn).unwrap_or(false) { crate::fail!("Conversation {session} of {cid} is not on this machine: {kind} keeps no file of it. Nothing was opened."); }
    // Only its own: a conversation that names another task, or ran in another task's worktree, is never taken; one named
    // with --session is taken only when the board started it for this task (its first prompt's line names it).
    match file.as_deref().and_then(task_of) {
        Some(of) if of != cid && of != cur.s("as") => crate::fail!("Conversation {session} is not one of {cid}'s: it is {of}'s. Nothing was opened."),
        None if session != cur.s("session") && file.is_none() => crate::fail!("Conversation {session} cannot be told to be {cid}'s: {kind} keeps no file of it. Only the one the board knows, {}, can be reopened.", cur.s("session")),
        None if session != cur.s("session") => crate::fail!("Conversation {session} was not started for {cid}: it names no task of the board. Nothing was opened."),
        _ => {}
    }
    let root = folder_of(&cid);
    let folder = file.as_deref().and_then(first_cwd).or_else(|| Some(cur.t("worktree")).filter(|w| !w.is_empty()).map(PathBuf::from)).unwrap_or_else(|| cwd_of(&cur));
    if let Some(of) = worktree_of(&folder, &cid) { crate::fail!("The folder conversation {session} ran in, {}, is {of}'s worktree: it is not {cid}'s to reopen. Nothing was opened.", folder.display()); }
    // A worktree already there is taken only when it is the task's own: the one it names, or one on its branch. The
    // clean-up after `finish` removes it, so one the board did not make for this task is never taken.
    if folder.join(".git").is_file() && !own_worktree(&folder, &cur) { crate::fail!("The folder conversation {session} ran in, {}, is no worktree the board made for {cid}: it is not {cid}'s to reopen. Nothing was opened.", folder.display()); }
    let (made, branch) = (!folder.exists(), cur.t("branch"));
    let had_branch = !branch.is_empty() && git_ok(&root, &["rev-parse", "--verify", "--quiet", &format!("refs/heads/{branch}")]);
    let tree = place(&root, &folder, &cur)?;
    // A reopening that fails takes away the worktree it made, and the branch it made with it.
    let undo = || if made && tree.is_some() {
        let _ = git_out(&root, &["worktree", "remove", "--force", &folder.display().to_string()]);
        if !branch.is_empty() && !had_branch { let _ = git_out(&root, &["branch", "-D", &branch]); }
    };
    // Made again, it is prepared as a fresh one is (setup.rs): a launcher in front of the program may refuse it otherwise.
    if let Some(w) = tree.as_deref().filter(|_| made) {
        let cmd = super::setup::command(&cur);
        let out = if cmd.is_empty() { None } else { Some(super::setup::run(&cur, &cmd, w, &root, None)) };
        if let Some(out) = out.filter(|o| !o.ok) {
            undo();
            crate::fail!("The setup of {cid}'s worktree, made again at {}, failed: {cmd}\n{}\nNothing was opened.", w.display(), out.out.trim());
        }
    }
    let head = tree.as_deref().map(flow::git::head_of).unwrap_or_default();
    // The checkout as it stands now, what it had unsaved too: the chat's changes are only what differs from it.
    let mark = if crate::store::repos::is_repo(&folder) { crate::research::start_mark(&folder) } else { None };
    let before = cur.clone();
    let t = update_wait(&cid, 10000, |t| {
        if !finished(t) || runner_alive(t) { crate::fail!("{cid} was started again meanwhile: nothing was opened."); }
        let from: Obj = KEPT.iter().filter(|k| t.contains_key(**k)).map(|k| (k.to_string(), t.at(k).clone())).collect();
        t.put("reopened", json!({ "at": now(), "session": session, "head": head, "mark": mark, "from": from })); // `head`: what the chat's changes count from
        t.put("archivedAt", Value::Null); t.put("tidy", Value::Null); t.del("researchOpen");
        t.put("chatRun", true); // its agent is told the chat's rules, and it rests until the human writes (chat_rest.rs)
        if session != t.s("session") { t.put("session", session.clone()); t.put("transcript", Value::Null); }
        if let Some(w) = &tree { t.put("worktree", w.display().to_string()); }
        Ok(Change::Write)
    }).inspect_err(|_| undo())?;
    let opened = open_and_start(&t, &session, session == before.s("session"));
    let (pane, has_agent) = match opened {
        Ok(x) => x,
        Err(e) => { // as it was: nothing of the reopening stays
            let _ = update_wait(&cid, 10000, |c| { for k in ["reopened", "archivedAt", "tidy", "chatRun", "session", "transcript", "worktree", "link", "stage"] { c.insert(k.to_string(), before.at(k).clone()); } Ok(Change::Write) });
            undo();
            return Err(e);
        }
    };
    // A done task is started again only by what a person or a session asked for: this is that (store/tasks.rs).
    let t = crate::store::tasks::reopen(&cid, |c| {
        c.put("stage", "asks"); c.put("kind", crate::chat_rest::KIND); c.put("msg", WAITS); c.put("since", now());
        c.put("turnOpen", false); c.put("turnBy", Value::Null); c.put("expectedWake", Value::Null); c.put("failure", Value::Null); c.put("mergeIntent", Value::Null);
        Ok(Change::Write)
    })?;
    flow::sidebar::tell_sidebar(&t);
    let said = format!("{cid}: reopened in its conversation {session}, as a chat: finish {cid} ends it");
    Ok(Reopened { pane, has_agent, task: get(&cid).unwrap_or(t), said })
}
/// Its window: the pane it still has, or its space opened again; then its agent, started in that conversation. `same`:
/// the conversation is the one the task last had, so an agent still in its pane is already in it.
fn open_and_start(t: &Task, session: &str, same: bool) -> Res<(Value, bool)> {
    let api = flow::task::h(t);
    let id = t.t("id");
    let pane = if t.at("link").b("pane") { api.pane_get(t.at("link").s("pane")) } else { None };
    let mut opened = None; // a space opened for it here, closed again if its agent does not start
    let pane = match pane {
        Some(p) if api.agent_get(p.s("pane_id"))?.is_some() => {
            if same { return Ok((p, true)); }
            crate::fail!("{id}'s terminal still has an agent in another conversation. Stop it first: herdr-projects stop {id}.");
        }
        Some(p) => p,
        None => {
            let (_, p, _) = crate::sleep::wake::reopen_space(&id)?;
            opened = Some(p.t("workspace_id"));
            p
        }
    };
    if t.at("link").s("pane") != pane.s("pane_id") { let p = pane.clone(); update_wait(&id, 10000, |c| { link_pane(c, &p, "", true); Ok(Change::Write) })?; }
    if let Err(e) = start_agent_as(&id, &mut Guard::free(&id), "", Some(session), true) {
        if let Some(ws) = opened { let _ = api.workspace_close(&ws); }
        return Err(e);
    }
    Ok((pane, true))
}
/// Where it works now: the folder its conversation ran in. A worktree of the repo that the clean-up removed is made
/// again at the same path (so the agent's program finds the conversation under that folder), on the task's branch:
/// the branch itself when it is still there, otherwise made again on the last commit of its work. Some(path) for a
/// linked worktree.
fn place(root: &Path, folder: &Path, t: &Task) -> Res<Option<PathBuf>> {
    let linked = |p: &Path| p.join(".git").is_file();
    if folder.exists() { return Ok(linked(folder).then(|| folder.to_path_buf())); }
    let same = |a: &Path, b: &Path| std::fs::canonicalize(a).unwrap_or(a.to_path_buf()) == std::fs::canonicalize(b).unwrap_or(b.to_path_buf());
    if same(folder, root) || !can_worktree(root) { crate::fail!("The folder its conversation ran in, {}, is gone, and it is no worktree of a repo to make again.", folder.display()); }
    let _ = git_out(root, &["worktree", "prune"]);
    let f = folder.display().to_string();
    let branch = t.t("branch");
    let on_branch = !branch.is_empty() && git_ok(root, &["rev-parse", "--verify", "--quiet", &format!("refs/heads/{branch}")]) && git_ok(root, &["worktree", "add", &f, &branch]);
    if !on_branch {
        let tries = [t.t("prHead"), t.t("mergeCommit"), if branch.is_empty() { String::new() } else { format!("origin/{branch}") }, t.t("baseSha"), "HEAD".into()];
        let at = tries.into_iter().find(|c| !c.is_empty() && git_ok(root, &["rev-parse", "--verify", "--quiet", &format!("{c}^{{commit}}")])).ok_or("the repo has no commit to make its worktree on")?;
        // Its branch, made again there (the clean-up deletes it with the rest); with its name taken, on no branch.
        let made = !branch.is_empty() && !git_ok(root, &["rev-parse", "--verify", "--quiet", &format!("refs/heads/{branch}")]) && git_ok(root, &["worktree", "add", "-b", &branch, &f, &at]);
        if !made { git_out(root, &["worktree", "add", "--detach", &f, &at])?; }
    }
    super::worktree::copy_includes(root, folder, &list_of(&setting("workspace.include", Some(t))));
    Ok(Some(folder.to_path_buf()))
}
/// The folder a conversation file says it was started in: its first `cwd` (Claude Code's lines, pi's first line),
/// or the one in its first record's payload (Codex).
pub fn first_cwd(file: &Path) -> Option<PathBuf> {
    use std::io::BufRead;
    let f = std::fs::File::open(file).ok()?;
    std::io::BufReader::new(f).lines().take(200).map_while(Result::ok).find_map(|l| {
        let v: Value = serde_json::from_str(&l).ok()?;
        [v.at("cwd"), v.at("payload").at("cwd")].into_iter().find_map(|c| c.as_str().filter(|s| !s.is_empty()).map(PathBuf::from))
    })
}
/// The task a conversation was started for: its very first message, the board's first prompt, starts with the line
/// every worker's prompt starts with (rules.rs: `task_line`). Only that message counts, never a later one quoting it,
/// the program's own words or a tool's output. What the program puts there itself (Claude Code's meta lines, Codex's
/// AGENTS.md and environment) is passed over.
fn task_of(file: &Path) -> Option<String> {
    use std::io::BufRead;
    let re = regex::Regex::new(r"^Work board task (\S+), role: (agent|planner)").ok()?;
    let f = std::fs::File::open(file).ok()?;
    let said = |v: &Value| -> Option<String> {
        let m = [v.at("message"), v.at("payload")].into_iter().find(|m| m.is_object()).unwrap_or(v);
        if m.s("role") != "user" || v.b("isMeta") { return None; }
        let text: String = match m.at("content") { Value::String(s) => s.clone(), Value::Array(a) => a.iter().filter(|x| ["text", "input_text"].contains(&x.s("type"))).map(|x| x.t("text")).collect(), _ => String::new() };
        let text = crate::agents::talk::unwrap_paste(&text);
        let own = ["# AGENTS.md instructions", "<environment_context>", "<user_instructions>", "<INSTRUCTIONS>", "<local-command-caveat>", "<system-reminder>"];
        (!text.is_empty() && !own.iter().any(|o| text.starts_with(o))).then_some(text)
    };
    let first = std::io::BufReader::new(f).lines().take(200).map_while(Result::ok).find_map(|l| said(&serde_json::from_str(&l).ok()?))?;
    re.captures(&first).map(|c| c[1].to_string())
}
/// Whether an existing worktree is the task's own: the one it names, or one with its branch checked out.
fn own_worktree(folder: &Path, t: &Task) -> bool {
    let real = |p: &Path| std::fs::canonicalize(p).unwrap_or(p.to_path_buf());
    (t.b("worktree") && real(Path::new(t.s("worktree"))) == real(folder))
        || (t.b("branch") && git_out(folder, &["branch", "--show-current"]).map(|b| b.trim() == t.s("branch")).unwrap_or(false))
}
/// Another task (archived ones too) whose worktree that folder is.
fn worktree_of(folder: &Path, id: &str) -> Option<String> {
    let real = |p: &Path| std::fs::canonicalize(p).unwrap_or(p.to_path_buf());
    let f = real(folder);
    crate::store::tasks::list(crate::store::tasks::ListOpts { include_archived: true, ..Default::default() }).into_iter()
        .find(|t| t.s("id") != id && !t.s("worktree").is_empty() && real(Path::new(t.s("worktree"))) == f).map(|t| t.t("id"))
}
