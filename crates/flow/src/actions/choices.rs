//! A choice a task's agent took by itself (`report <id> --choix`): noted on the task, which goes on as it was. Each has
//! a number there. One that changes files is in a commit of its own, whose message ends with `Choix: <id>#<n>`.
//! `ready` is refused while the branch lacks that commit as it was reported, while a choice is in
//! two commits that are not the same change or a commit carries two; a refused `ready` takes back the one before it.
//! A choice reported again (its commit names it, or the same question and option) is the one it was, not a new one.
//! Kept on the task: `choix`, every choice ({n, of, question, option, pourquoi, preuve, commit, aConfirmer, at}; `of` the
//! id its line names, an attempt's for one made there), and `choixBranch`, the numbers made on the branch it has now.
use crate::err::Res;
use crate::flow::ready;
use crate::json::*;
use super::choice_lines::{line, names, of_message};
use crate::store::repos::{folder_of, git_out};
use crate::store::tasks::{assert_unarchived, find, one_line, update, Change, Task};
use std::path::PathBuf;

#[derive(Default)]
pub struct Choice { pub question: String, pub option: String, pub pourquoi: String, pub preuve: String, pub commit: Option<String>, pub own: &'static str }

fn next(t: &Obj) -> i64 { t.arr("choix").last().map(|c| c.i("n")).unwrap_or(0) + 1 }
fn tree_of(t: &Obj) -> PathBuf { if t.b("worktree") { PathBuf::from(t.s("worktree")) } else { folder_of(t.s("id")) } }
/// How a choice is reported, for an agent told not to wait.
pub fn form(t: &Obj) -> String { form_for(t, &next(t).to_string()) }
/// The same for every choice to come: <n> stands for the number, and the next one is said.
pub fn form_of_any(t: &Obj) -> String { format!("{} (<n> is {} for your next choice, one more for each after it)", form_for(t, "<n>"), next(t)) }
fn form_for(t: &Obj, n: &str) -> String {
    let id = t.s("id");
    let key = crate::store::keys::say_id(id, &crate::store::keys::repo_keys());
    let also = if key == id { String::new() } else { format!(" (or Choix: {key}#{n})") };
    format!("report {id} --choix --question \"<question>\" --option \"<the option you take>\" --pourquoi \"<why>\" --preuve \"<proof>\" [--commit <sha>]. One that changes files is in a commit of its own, whose message ends with the line Choix: {id}#{n}{also}")
}
pub fn note(id: &str, c: Choice) -> Res<(Task, String)> {
    let cur = find(id)?;
    let id = cur.s("id");
    if c.own != "agent" { crate::fail!("--choix is how a task's own agent notes a choice it took: {id} is not yours."); }
    if cur.s("stage") == "done" { crate::fail!("{id} is done already: say your choice in your last message."); }
    let mut kept = obj(json!({ "n": 0, "of": id }));
    for (k, v) in [("question", &c.question), ("option", &c.option), ("pourquoi", &c.pourquoi), ("preuve", &c.preuve)] {
        let v = one_line(v, 2048);
        if v.is_empty() { crate::fail!("{id}: a choice needs --{k}. Run: {}", form(&cur)); }
        kept.put(k, v);
    }
    let sha = match &c.commit {
        None => Value::Null,
        Some(s) if s.starts_with('-') => crate::fail!("{id}: \"{s}\" is no commit."),
        Some(s) => match git_out(&tree_of(&cur), &["rev-parse", "--verify", "--quiet", &format!("{s}^{{commit}}")]) {
            Ok(full) if !s.is_empty() => json!(full),
            _ => crate::fail!("{id}: \"{s}\" is no commit here. Give the commit that holds this choice alone, or no --commit when it changes no file."),
        },
    };
    let held = !sha.is_null();
    kept.put("commit", sha); kept.put("aConfirmer", Value::Null); kept.put("at", crate::clock::now());
    let (mut n, mut back, mut gone) = (0, false, vec![]);
    let t = update(id, |t| {
        assert_unarchived(t)?;
        if t.s("stage") == "done" { crate::fail!("{} is done already: say your choice in your last message.", t.s("id")); }
        let mut all = t.arr("choix").to_vec();
        if let Some(i) = again(t, &kept) {
            n = all[i].i("n");
            for k in ["n", "of", "nOf", "aConfirmer"] { if let Some(v) = all[i].get(k) { kept.put(k, v.clone()); } }
            super::reread::carry(&all[i], &mut kept);
            all[i] = Value::Object(kept.clone());
            gone = doubles(t, &all[i]);
            all.retain(|c| !gone.contains(&c.i("n")));
            let here: Vec<Value> = t.arr("choixBranch").iter().filter(|x| !gone.contains(&x.as_i64().unwrap_or(0))).cloned().collect();
            t.put("choixBranch", here);
        } else {
            n = next(t);
            kept.put("n", n);
            all.push(Value::Object(kept.clone()));
            let mut here = t.arr("choixBranch").to_vec(); here.push(json!(n)); t.put("choixBranch", here);
        }
        t.put("choix", all);
        // The branch was looked at when it said ready: a commit named since is looked at by the next one.
        back = held && withdraw(t);
        Ok(Change::Write)
    })?;
    let mut said = format!("{id}: choice {n} noted. Carry on.");
    if held { said += &format!(" Its commit's message must end with the line {} and no other such line, or your ready is refused.", t.arr("choix").iter().find(|c| c.i("n") == n).map(|c| line(c.s("of"), nb(c))).unwrap_or_default()); }
    if !gone.is_empty() { said += &format!(" Choice {} named the same choice: it is gone.", gone.iter().map(|g| g.to_string()).collect::<Vec<_>>().join(", ")); }
    if back { said += " Your ready no longer stands: report it again when you stop."; }
    Ok((t, said))
}
/// What its agent reported ready no longer stands: the report is taken back, and a finish line under way for it, also one
/// that took the report and is still at its first step, loses the task at once (runner.rs: every step of its Guard asks
/// whether the marker is its own). A task that waits for you goes on waiting; a chat during a review leaves it to the
/// review's end. Whether there was one to take back.
pub fn withdraw(t: &mut Task) -> bool {
    let pending = ready::pending(t);
    if pending { ready::cancel(t); }
    if crate::flow::chat::during(t) && ["reviewing", "reviewneeds"].contains(&t.s("stage")) { return pending; }
    let taking = t.s("stage") == "working" && t.at("runner").s("job") == "finish";
    let under_way = !["working", "asks", "stopped", "todo", "progress", "queued", "starting", "setup", "plan", "pick"].contains(&t.s("stage"));
    if !pending && !taking && !under_way { return false; }
    ready::next_report(t);
    if taking || under_way { t.put("runner", Value::Null); t.put("stage", "working"); t.put("msg", ""); t.del("kind"); t.put("turnOpen", true); }
    true
}
/// The branch's commits, each with the choices its message's last lines name.
fn carried(t: &Task) -> Res<Vec<(String, Vec<String>)>> {
    let range = if t.b("baseSha") { format!("{}..HEAD", t.s("baseSha")) } else { "HEAD".into() };
    let log = git_out(&tree_of(t), &["log", "--format=%H%x1f%B%x1e", &range])?;
    Ok(log.split('\u{1e}').filter_map(|l| l.trim_start().split_once('\u{1f}')).map(|(sha, msg)| (sha.to_string(), of_message(msg))).collect())
}
/// Words alike once letter case and spaces are set aside.
fn same_words(a: &str, b: &str) -> bool { let w = |s: &str| s.to_lowercase().split_whitespace().collect::<Vec<_>>().join(" "); w(a) == w(b) }
/// The choice of this branch that a report is of again: the one its commit's only line names; for a commit with no
/// such line, or none, the one with the same question and option.
fn again(t: &Task, kept: &Obj) -> Option<usize> {
    let all = t.arr("choix");
    let here = |c: &Value| t.arr("choixBranch").contains(c.at("n"));
    let named = if kept.b("commit") { carried(t).ok().and_then(|cs| cs.into_iter().find(|c| c.0 == kept.s("commit"))).map(|c| c.1).unwrap_or_default() } else { vec![] };
    // A commit whose line names a number is that choice, or a new one.
    if let [named] = named.as_slice() { return all.iter().position(|c| here(c) && names(named, c.s("of"), nb(c))); }
    if !named.is_empty() { return None; }
    all.iter().position(|c| here(c) && same_words(c.s("question"), kept.s("question")) && same_words(c.s("option"), kept.s("option")))
}
/// The other choices of this branch that are `c` itself: reported with a commit whose only line names `c`, or with
/// `c`'s commit.
fn doubles(t: &Task, c: &Value) -> Vec<i64> {
    let commits = carried(t).unwrap_or_default();
    let names_c = |sha: &str| commits.iter().find(|x| x.0 == sha).is_some_and(|x| matches!(x.1.as_slice(), [one] if names(one, c.s("of"), nb(c))));
    t.arr("choix").iter().filter(|x| x.i("n") != c.i("n") && t.arr("choixBranch").contains(x.at("n")) && x.b("commit") && (x.s("commit") == c.s("commit") || names_c(x.s("commit")))).map(|x| x.i("n")).collect()
}
/// What a commit changes, as git shows it.
fn change(tree: &std::path::Path, sha: &str) -> Res<String> { git_out(tree, &["diff-tree", "--root", "-p", "--no-commit-id", sha]) }
/// The number a choice has in its commit's line.
fn nb(c: &Value) -> i64 { if c.has("nOf") { c.i("nOf") } else { c.i("n") } }
/// At `ready`: each choice of this branch that was reported with a commit has that commit there, its own and alone in it.
pub fn check(t: &Task) -> Res<()> {
    let all = t.arr("choix");
    let here = t.arr("choixBranch");
    if here.is_empty() { return Ok(()); }
    let held = |c: &Value| c.b("commit") && here.contains(c.at("n"));
    if !all.iter().any(held) { return Ok(()); }
    let tree = tree_of(t);
    let commits = carried(t)?;
    for c in all.iter().filter(|c| held(c)) {
        let (of, n) = (c.t("of"), c.i("n"));
        let nb = nb(c);
        let mine: Vec<_> = commits.iter().filter(|(_, v)| v.iter().any(|x| names(x, &of, nb))).collect();
        let want = line(&of, nb);
        if let Some((sha, _)) = mine.iter().find(|(_, v)| v.len() > 1) { crate::fail!("{}: commit {} carries two choices. Each choice is in a commit of its own, whose message ends with one line ({want}). Split it, then report ready again.", t.s("id"), &sha[..10]); }
        let was = c.t("commit");
        let again = "When its commit was rewritten (amended, rebased) or is another one now, say so: run report --choix again with --commit of the commit that holds it whole.";
        // The commit reported and copies of the very same change (one amended and the first brought back by a merge).
        let mine = if mine.len() > 1 && mine.iter().any(|m| m.0 == was) {
            let one = change(&tree, &was)?;
            let mut kept = vec![];
            for m in mine { if m.0 == was || change(&tree, &m.0)? != one { kept.push(m); } }
            kept
        } else { mine };
        if mine.len() > 1 { crate::fail!("{}: choice {n} is in {} commits of the branch ({want}). Put it in one, alone, then report ready again. {again}", t.s("id"), mine.len()); }
        let Some((sha, _)) = mine.first() else {
            if let Some(m) = commits.iter().find(|x| x.0 == was).and_then(|x| match x.1.as_slice() { [one] => all.iter().find(|o| o.i("n") != n && here.contains(o.at("n")) && names(one, o.s("of"), self::nb(o))), _ => None }) {
                crate::fail!("{}: choice {n} was reported with commit {}, whose line names choice {}: it is that choice again. Run report --choix again for choice {} with --commit {}: choice {n} then goes, and the branch stays as it is.", t.s("id"), &was[..10], m.i("n"), m.i("n"), &was[..10]);
            }
            crate::fail!("{}: choice {n} was reported with commit {}, and no commit of the branch carries it. Put its change in a commit of its own whose message ends with the line {want} (in its last paragraph, beside lines such as Co-Authored-By), then report ready again. {again} To undo a choice, git revert its commit and leave the commit there.", t.s("id"), &was[..10]);
        };
        if *sha != was { crate::fail!("{}: commit {} names choice {n} ({want}), and choice {n} was reported with commit {}. {again}", t.s("id"), &sha[..10], &was[..10]); }
        if git_out(&tree, &["rev-list", "--no-walk", "--merges", sha])? == *sha { crate::fail!("{}: commit {} of choice {n} is a merge, which git revert cannot undo alone. Put the choice's change in an ordinary commit of its own. {again}", t.s("id"), &sha[..10]); }
        if git_out(&tree, &["diff-tree", "--root", "-r", "--no-commit-id", "--name-only", sha])?.is_empty() { crate::fail!("{}: commit {} of choice {n} changes no file, so git revert of it undoes nothing. {again}", t.s("id"), &sha[..10]); }
    }
    Ok(())
}
/// The chosen attempt's choices become the task's, after those it had, numbered on from them. `nOf`: the number each has
/// in its commit's line.
pub fn adopt(t: &mut Task, kid: &Task) {
    let here: Vec<i64> = kid.arr("choixBranch").iter().filter_map(Value::as_i64).collect();
    let (mut all, mut mine) = (t.arr("choix").to_vec(), vec![]);
    for c in kid.arr("choix") {
        let mut c = c.clone();
        let (was, n) = (c.i("n"), all.last().map(|x| x.i("n")).unwrap_or(0) + 1);
        c["n"] = json!(n); c["nOf"] = json!(was);
        if here.contains(&was) { mine.push(n); }
        all.push(c);
    }
    if !all.is_empty() { t.put("choix", all); }
    t.put("choixBranch", mine);
}
