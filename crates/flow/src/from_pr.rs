//! A pull request opened outside the board and taken over by it (`add --from-pr`, docs/from-pr.md): what is read of it
//! and refused, its own branch as the task's worktree, the first agent, started only for work sent back, and the
//! commits pushed to it meanwhile.
use crate::clock::now;
use crate::delegate::{first_prompt, launch::agent_now, start_agent_as};
use crate::err::Res;
use crate::flow;
use crate::flow::git::{gh, has_origin, pr_number, remote_head};
use crate::json::*;
use crate::runner::Guard;
use crate::store::fetch;
use crate::store::inbox::pending_text;
use crate::store::repos::{git_out, primary_root};
use crate::store::settings::places::repo_file;
use crate::store::tasks::{find, update_wait, Change, Task};
use std::path::Path;

/// On the task: `{ url, branch, base }`.
pub const KEY: &str = "fromPr";
pub fn is(t: &Obj) -> bool { t.at(KEY).is_object() }
/// No agent of its own has started on it yet.
pub fn agentless(t: &Obj) -> bool { is(t) && !t.b("startedAgentAt") }

/// The open pull request `n` of the repo in `folder`, read before there is a task: what is missing or of another type
/// is refused as what says no is.
pub fn read(folder: &Path, n: &str) -> Res<Obj> { look(folder, n).map_err(|e| format!("--from-pr {n}: {}. Nothing was added.", e.msg.trim().trim_end_matches('.')).into()) }
fn look(folder: &Path, n: &str) -> Res<Obj> {
    if n.parse::<u64>().unwrap_or(0) == 0 || n.starts_with('+') { crate::fail!("it needs the number of a pull request"); }
    let root = primary_root(folder);
    if !root.join(".herdr-projects.json").is_file() { crate::fail!("the board does not drive {}: it has no .herdr-projects.json at its root", root.display()); }
    if !has_origin(&root) { crate::fail!("{} has no remote named origin", root.display()); }
    let r = gh(&["pr", "view", n, "--json", "url,title,body,state,isCrossRepository,headRefName,baseRefName,headRefOid"], &root, 60000);
    if r.status != 0 { crate::fail!("GitHub did not give it: {}", r.stderr.trim()); }
    let v: Value = serde_json::from_str(&r.stdout)?;
    if v.at("state") != &json!("OPEN") { crate::fail!("its state is {}, not open", if v.b("state") { v.t("state").to_lowercase() } else { "unknown".into() }); }
    if v.at("isCrossRepository") != &json!(false) { crate::fail!("it comes from a fork, or GitHub does not say that it does not"); }
    if pr_number(v.s("url")) != n { crate::fail!("GitHub did not answer with pull request {n}"); }
    let (branch, base) = (v.t("headRefName"), v.t("baseRefName"));
    if branch.is_empty() || base.is_empty() { crate::fail!("GitHub did not say its branch and the branch it merges into"); }
    if base != "main" { crate::fail!("it merges into {base}, not main"); }
    own_branch(&root, &branch, &base)?;
    if v.t("headRefOid").is_empty() || remote_head(&root, &branch) != v.s("headRefOid") { crate::fail!("origin does not hold its head on {branch}. If it was just pushed to, try again"); }
    usable(&root, &branch)?;
    Ok(obj(json!({ "url": v.at("url"), "title": v.at("title"), "body": v.at("body"), "branch": branch, "base": base })))
}
/// Refused for the branch the pull request merges into and for origin's default one, as origin names it now: the board
/// sends its branch before any yes.
fn own_branch(root: &Path, branch: &str, base: &str) -> Res<()> {
    let said = fetch::quiet_git(root, &["ls-remote", "--symref", "origin", "HEAD"], 10000).map_err(|e| crate::err::Error::new(format!("origin did not say its default branch: {e}")))?;
    let Some(default) = said.lines().find_map(|l| l.strip_prefix("ref: refs/heads/").and_then(|r| r.split('\t').next())) else { crate::fail!("origin did not say its default branch") };
    if branch == base || branch == default { crate::fail!("its branch is {branch}, {}: the board does not write on it", if branch == default { "origin's default branch" } else { "the one it merges into" }); }
    Ok(())
}
/// The pull request's branch, fetched, and free for a worktree: its commit at origin. Refused when a checkout has it, or
/// when it has commits here that origin does not.
fn usable(root: &Path, branch: &str) -> Res<String> {
    fetch::fetch_branch(root, branch)?;
    let head = git_out(root, &["rev-parse", &format!("refs/remotes/origin/{branch}")])?;
    let local = format!("refs/heads/{branch}");
    let mut at = "";
    let trees = git_out(root, &["worktree", "list", "--porcelain"])?;
    for l in trees.lines() {
        if let Some(p) = l.strip_prefix("worktree ") { at = p; }
        if l == format!("branch {local}") { crate::fail!("its branch {branch} is checked out in {at}. Free it first, its files stay as they are: git -C {} switch --detach", crate::util::shq(at)); }
    }
    if git_out(root, &["rev-parse", "--verify", "-q", &local]).is_ok() && git_out(root, &["merge-base", "--is-ancestor", &local, &head]).is_err() { crate::fail!("its branch {branch} has commits in {} that were not pushed. Push them, or remove that branch, first", root.display()); }
    Ok(head)
}
/// What the task just added keeps of it.
pub fn mark(t: &mut Obj, pr: &Obj) { t.put(KEY, json!({ "url": pr.at("url"), "branch": pr.at("branch"), "base": pr.at("base") })); }

/// The task's worktree, on the pull request's own branch: what herdr answered, and what the task keeps of it.
pub fn worktree(root: &Path, t: &Task, make: impl FnOnce(&str, &str) -> Res<Value>) -> Res<(Value, Obj)> {
    let p = t.at(KEY);
    let branch = p.s("branch");
    let head = usable(root, branch)?;
    let local = format!("refs/heads/{branch}");
    if git_out(root, &["rev-parse", "--verify", "-q", &local]).is_ok() { git_out(root, &["update-ref", &local, &head])?; }
    fetch::fetch_branch(root, p.s("base"))?;
    let from = format!("origin/{}", p.s("base"));
    let base = git_out(root, &["merge-base", &head, &format!("refs/remotes/{from}")])?;
    let res = make(branch, &head)?;
    let dir = if res.at("worktree").b("path") { res.at("worktree").t("path") } else { res.at("workspace").at("worktree").t("checkout_path") };
    // The repo's own file, never as the pull request has it: that would choose its own check.
    let (facts, refused) = repo_file(root, Some(&base));
    Ok((res, obj(json!({ "worktree": dir, "branch": branch, "from": from, "baseSha": base, "repoFile": facts, "repoRefused": refused, "fresh": true, "ownNote": true,
        "pr": p.at("url"), "prHead": head, "prSeen": "", "prState": "waiting" }))))
}
/// Its start, in place of an agent's: the finish line. False: words came for its agent meanwhile (actions/starting.rs),
/// so an agent starts on it with them.
pub fn begin(id: &str, g: &mut Guard) -> Res<bool> {
    let t = g.set(|t| { if pending_text(id).is_empty() { t.put("stage", "checking"); t.put("msg", "Checking the pull request"); } })?;
    if t.s("stage") != "checking" { return Ok(false); }
    flow::sidebar::tell_sidebar(&t);
    crate::finish::pipeline::pipeline(id, g, &format!("{}, opened outside the board: {}", t.at(KEY).s("url"), t.s("title")), false, "", None)?;
    Ok(true)
}
/// The fields of the turn about to come, put back once the program is started (as sleep/wake.rs does).
const KEPT: [&str; 6] = ["stage", "armedAt", "expectedWake", "turnOpen", "turnBy", "msg"];
/// Work sent back with no agent on it: one starts on the pull request's branch, with the task and `text`.
pub fn first_agent(id: &str, text: &str, wake: Option<Value>) -> Res<&'static str> {
    let mut t = find(id)?;
    let kept: Obj = KEPT.iter().map(|k| (k.to_string(), t.at(k).clone())).collect();
    if flow::task::h(&t).pane_get(t.at("link").s("pane")).is_none() { t = crate::sleep::wake::reopen_space(id)?.2; }
    let t = agent_now(&mut Guard::free(id), t)?;
    let prompt = [first_prompt(&t), told(&t), text.to_string()].join("\n\n");
    let started = start_agent_as(id, &mut Guard::free(id), "", None, true);
    let t = update_wait(id, 10000, |c| { for (k, v) in &kept { c.insert(k.clone(), v.clone()); } Ok(Change::Write) })?;
    started?;
    flow::send::deliver(&t, &prompt, wake, true)
}
pub fn told(t: &Obj) -> String { format!("The work is already on your branch, {}, the branch of the pull request {}, opened by someone else. Look at it first (git log, git diff), and go on from where it stands: do not start over, and do not rewrite its commits.", t.s("branch"), t.s("pr")) }

/// What origin holds of the pull request's branch, with the commits the worktree lacks brought in: its head, and whether
/// there were some. None: origin cannot be reached, or has no such branch (nothing is put there: `lease`). Commits it
/// held and holds no more were taken off it: refused, unless the worktree has none of them either.
pub fn take_in(t: &Obj, tree: &Path) -> Res<Option<(String, bool)>> {
    let branch = t.s("branch");
    if let Err(e) = fetch::fetch_branch(tree, branch) { if fetch::unreachable(&e.msg) || fetch::no_such_branch(&e.msg) { return Ok(None); } return Err(e); }
    let theirs = git_out(tree, &["rev-parse", &format!("refs/remotes/origin/{branch}")])?;
    let within = |a: &str, b: &str| git_out(tree, &["merge-base", "--is-ancestor", a, b]).is_ok();
    if !within(t.s("prHead"), &theirs) && !within("HEAD", &theirs) { crate::fail!("Commits were taken off the pull request: origin held {} and now holds {theirs}. Nothing was put back. Bring this branch to origin's (git reset --hard origin/{branch}), with the corrections that still hold, then finish again.", t.s("prHead")); }
    if within(&theirs, "HEAD") { return Ok(Some((theirs, false))); }
    let before = crate::flow::git::head_of(tree);
    let merged = crate::git_lock::before_merge(tree).and_then(|_| git_out(tree, &["merge", "--no-edit", &theirs]).map_err(|e| crate::git_lock::after_merge(tree, &before, e.msg)));
    if let Err(f) = merged { crate::fail!("{}", f.words()); }
    Ok(Some((theirs, true)))
}
/// How its branch is sent: only onto the head last seen there, and only with that head in it. Nothing is written over,
/// and what was taken off meanwhile is not put back. Never onto a main branch.
pub fn lease(t: &Obj, tree: &Path) -> Res<String> {
    own_branch(tree, t.s("branch"), t.at(KEY).s("base"))?;
    if git_out(tree, &["merge-base", "--is-ancestor", t.s("prHead"), "HEAD"]).is_err() { crate::fail!("the branch does not hold the pull request's head {}", t.s("prHead")); }
    Ok(format!("--force-with-lease=refs/heads/{}:{}", t.s("branch"), t.s("prHead")))
}
/// Origin does not say that the pull request's branch holds `head` now (another commit, no such branch, no answer).
pub fn moved(t: &Obj, root: &Path, head: &str) -> bool { is(t) && remote_head(root, t.s("branch")) != head }
/// It holds another commit there.
pub fn pushed(t: &Obj, root: &Path, head: &str) -> bool { is(t) && ![String::new(), head.to_string()].contains(&remote_head(root, t.s("branch"))) }
/// A yes is for the exact head it was given to: at any other, also with main alone merged in, it stands no more.
pub fn hold_to(t: &mut Task, head: &str) { if is(t) && t.b("mergeIntent") && t.at("mergeIntent").s("verifiedHead") != head { withdraw(t); } }
fn withdraw(t: &mut Task) {
    if t.b("mergeIntent") && !t.at("mergeIntent").b("auto") { t.put("requireApproval", true); }
    t.put("mergeIntent", Value::Null); t.put("autoMerge", false); t.put("autoMergeLocal", false);
}
/// A commit was pushed to it: no yes covers it, and it goes through the finish line again.
pub fn reopened(t: &mut Task) {
    withdraw(t);
    t.put("stage", "checking"); t.put("since", now()); t.put("msg", "Checking the commits pushed to the pull request");
}
/// The same, from the merge itself.
pub fn again(id: &str, g: &mut Guard, t: &Task) -> Res<()> {
    g.set(reopened)?;
    crate::finish::pipeline::pipeline(id, g, t.s("summary"), false, "", None)
}
