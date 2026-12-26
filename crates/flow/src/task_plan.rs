//! The document that says what a task is to deliver: `add --plan`, its fingerprint, and `add --proposition`. Not the
//! plan an agent writes before it builds (plan.rs). Without `--plan` it is the pull request's description, or the task's.
use crate::after::far::is_far;
use crate::delegate::from::base_ref;
use crate::err::Res;
use crate::json::*;
use crate::store::repos::{folder_of, git_ok, git_out, git_root, NO_READ_LOCKS};
use crate::store::tasks::get;
use std::path::{Component, Path, PathBuf};
use std::process::{Command, Stdio};

const KEY: &str = "taskPlan";
pub fn fingerprint(text: &str) -> String { sha1_smol::Sha1::from(text).digest().to_string() }
/// A path inside the repo, as git names it; None for one that leaves it.
fn inside(path: &Path) -> Option<String> {
    let mut out = PathBuf::new();
    for c in path.components() {
        match c { Component::Normal(n) => out.push(n), Component::CurDir => {} Component::ParentDir => if !out.pop() { return None; }, _ => return None }
    }
    Some(out.display().to_string()).filter(|p| !p.is_empty())
}
/// What the plan and its QA read from git, every byte of it, whatever the settings: a submodule's pointer is never
/// left out of a diff or a status.
pub fn git_read(root: &Path, args: &[&str]) -> Res<Vec<u8>> {
    let mut a = args.to_vec();
    if ["diff", "status"].contains(&args[0]) { a.insert(1, "--ignore-submodules=none"); }
    let out = Command::new("git").args(&a).current_dir(root).env(NO_READ_LOCKS.0, NO_READ_LOCKS.1).stdin(Stdio::null()).output()?;
    if !out.status.success() { crate::fail!("git {}: {}", args.join(" "), String::from_utf8_lossy(&out.stderr).trim()); }
    Ok(out.stdout)
}
/// A file of the repo at a commit, whole: `git_out` trims what it gives, and a fingerprint is of every byte. Never a
/// symbolic link: what git keeps of it is its target's name, no document.
pub fn at_commit(root: &Path, commit: &str, path: &str) -> Res<String> {
    let listed = String::from_utf8(git_read(root, &["--literal-pathspecs", "ls-tree", "-z", "--full-tree", commit, "--", path]).unwrap_or_default()).unwrap_or_default();
    // `<mode> blob <object>\t<name>`: the object read is the one of that very name.
    let found = listed.split('\0').find_map(|e| e.split_once('\t').filter(|(m, name)| *name == path && m.starts_with("100")).and_then(|(m, _)| m.split(' ').nth(2)));
    let Some(object) = found else { crate::fail!("{path} is not a file of the repo at {commit}") };
    let Ok(blob) = git_read(root, &["cat-file", "blob", object]) else { crate::fail!("{path} is not a file of the repo at {commit}") };
    String::from_utf8(blob).map_err(|_| format!("{path} is not text").into())
}
/// Two checkouts of one repo share the git folder git itself names, wherever it is.
fn same_repo(a: &Path, b: &Path) -> bool {
    let store = |p: &Path| git_out(p, &["rev-parse", "--path-format=absolute", "--git-common-dir"]).ok().and_then(|d| Path::new(&d).canonicalize().ok());
    store(a).is_some_and(|s| store(b) == Some(s))
}
fn on_disk(path: &Path) -> Res<String> { std::fs::read_to_string(path).map_err(|e| format!("{} cannot be read: {e}", path.display()).into()) }

/// What `add --plan <path>` keeps on a task, looked up before there is one (`t`: its id's repo and its settings): a relative path is a file of its repo at the commit its branch starts
/// from; an absolute one too when it names such a file, or one tracked, in any checkout of it; else
/// the file on this machine's disk.
pub fn given(t: &Obj, path: &str) -> Res<Value> {
    let root = folder_of(t.s("id"));
    let found = || -> Res<(String, bool, String)> {
        let p = Path::new(path);
        if p.is_relative() {
            let Some(rel) = inside(p) else { crate::fail!("a relative path names a file of the repo") };
            let text = at_commit(&root, &base_ref(&root, t)?, &rel)?;
            return Ok((rel, true, text));
        }
        let text = on_disk(p)?;
        let real = p.canonicalize()?;
        // In any checkout of the repo.
        let top = git_root(real.parent().unwrap_or(&root));
        if let Some(rel) = real.strip_prefix(&top).ok().and_then(inside).filter(|_| same_repo(&top, &root)) {
            let there = base_ref(&root, t).and_then(|b| at_commit(&root, &b, &rel));
            let tracked = git_ok(&top, &["--literal-pathspecs", "ls-files", "--error-unmatch", "--", &rel]);
            if there.is_ok() || tracked { return Ok((rel, true, there?)); }
        }
        Ok((path.to_string(), false, text))
    };
    match found() {
        Ok((path, in_repo, text)) => Ok(json!({ "path": path, "inRepo": in_repo, "fingerprint": fingerprint(&text) })),
        Err(e) => crate::fail!("--plan {path}: {}. Nothing was added.", e.msg),
    }
}
/// The paths a `-z` git command lists, exactly as git has them: `git_out` trims what it gives, and a name may start or
/// end with a space. One that is no text cannot be named anywhere: an error.
pub fn paths_z(root: &Path, args: &[&str]) -> Res<Vec<String>> {
    git_read(root, args)?.split(|b| *b == 0).filter(|p| !p.is_empty()).map(|p| String::from_utf8(p.to_vec()).map_err(|_| format!("a path of the repo is not text: {}", String::from_utf8_lossy(p)).into())).collect()
}
/// The documents of the repo at `commit` that may be a copy of the plan: named as it is, or `prd.md`.
fn copies(root: &Path, commit: &str, name: &str) -> Res<Vec<String>> {
    let all = paths_z(root, &["ls-tree", "-r", "-z", "--name-only", "--full-tree", commit])?;
    Ok(all.into_iter().filter(|p| p.rsplit('/').next().is_some_and(|n| n == name || n == "prd.md")).collect())
}
/// A plan outside the repo, as the branch holds it: a proposition's copy of it, which it adds; for a build, the copy it
/// started from, which it may not take away. None: it started from no copy.
fn copy(t: &Obj, head: &str) -> Res<Option<String>> {
    let (root, p) = (folder_of(t.s("id")), t.at(KEY));
    let name = Path::new(p.s("path")).file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
    let base = [t.s("syncedTo"), t.s("baseSha"), t.s("from")].into_iter().find(|s| !s.is_empty()).unwrap_or("HEAD").to_string();
    let (was, is) = (copies(&root, &base, &name)?, copies(&root, head, &name)?);
    let ours = |text: &Res<String>| text.as_ref().is_ok_and(|x| intact(x, p.s("fingerprint")));
    if t.b("proposition") {
        let mut texts: Vec<Res<String>> = is.iter().filter(|f| !was.contains(f)).map(|f| at_commit(&root, head, f)).collect();
        if texts.is_empty() { crate::fail!("the proposition holds no copy of {}", p.s("path")); }
        let i = texts.iter().position(ours).unwrap_or(0);
        return texts.swap_remove(i).map(Some);
    }
    let mine: Vec<&String> = was.iter().filter(|f| ours(&at_commit(&root, &base, f))).collect();
    if let Some(f) = mine.iter().find(|f| !is.contains(f)) { crate::fail!("{f} is gone from the branch"); }
    let mut texts: Vec<Res<String>> = mine.iter().map(|f| at_commit(&root, head, f)).collect();
    if texts.is_empty() { return Ok(None); }
    let i = texts.iter().position(|x| !ours(x)).unwrap_or(0); // each copy is the plan: one that is not is what is read
    texts.swap_remove(i).map(Some)
}
/// A plan that cannot be read is the branch's own fault: it is a file of the repo, or one outside it that is still there.
pub fn in_branch(t: &Obj) -> bool { t.at(KEY).is_object() && (t.at(KEY).b("inRepo") || on_disk(Path::new(t.at(KEY).s("path"))).is_ok()) }
/// Is this the plan of that fingerprint, or that plan with nothing but `Amendement A<n>` blocks added at its end? A block
/// starts at a line of that name, as a heading or not, and ends at the next one; a heading of the plan's own (of its
/// level or above) is no part of it.
pub fn intact(text: &str, of: &str) -> bool {
    if fingerprint(text) == of { return true; }
    let block = regex::Regex::new(r"(?m)^(#{0,6}) ?Amendement A\d+\b.*$").unwrap();
    let heading = regex::Regex::new(r"(?m)^(#{1,6}) .*$").unwrap();
    for m in block.captures_iter(text) {
        let (at, level) = (m.get(0).unwrap().start(), m[1].len());
        let end = text[..at].trim_end().len();
        if !(end..=at).any(|k| text.is_char_boundary(k) && fingerprint(&text[..k]) == of) { continue; }
        return heading.captures_iter(&text[at..]).all(|h| block.is_match(&h[0]) || (level > 0 && h[1].len() > level));
    }
    false
}
/// The `--plan` document as it is now, None for a task without one. A file of the repo is read at `head`, the verified
/// head of the task's branch, never in the main checkout; one outside it as the branch holds its copy, else on disk.
pub fn read(t: &Obj, head: &str) -> Res<Option<String>> {
    let p = t.at(KEY);
    if !p.is_object() { return Ok(None); }
    if p.b("inRepo") { return at_commit(&folder_of(t.s("id")), head, p.s("path")).map(Some); }
    if let Some(text) = copy(t, head)? { return Ok(Some(text)); }
    on_disk(Path::new(p.s("path"))).map(Some)
}
/// A task that waits for a proposition, or waited for one, is that proposition's build.
pub fn is_build(t: &Obj) -> bool {
    let heard = crate::after::far::heard();
    !t.b("proposition") && crate::after::after_of(t).iter().any(|i| if is_far(i) { heard.at("tasks").at(i).b("proposition") } else { get(i).is_some_and(|d| d.b("proposition")) })
}
/// `details`' answer with the task's plan, and whether it is a proposition or the build of one.
pub fn with_plan(d: &mut Value) {
    let Some(t) = get(&d.at("task").t("id")) else { return };
    let Some(o) = d.as_object_mut() else { return };
    let mut p = t.o(KEY).cloned().unwrap_or_default();
    let says = if p.b("path") { p.t("path") } else if t.b("pr") { "description de la PR".into() } else { "description de la tâche".into() };
    p.put("says", format!("plan : {says}"));
    o.put(KEY, p); o.put("proposition", t.b("proposition")); o.put("build", is_build(&t)); o.put("risk", t.at("risk").clone()); o.put(crate::finish::risk_review::KEY, t.at(crate::finish::risk_review::KEY).clone());
}
/// The task just added, with its plan and its mark.
pub fn mark(t: &mut Obj, plan: Value, proposition: bool) {
    if plan.is_object() { t.put(KEY, plan); }
    if proposition { t.put("proposition", true); }
}
