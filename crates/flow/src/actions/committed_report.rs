//! A committed report, refused at `report --state ready`: a branch may add a `.md` or `.html` file only in the folders
//! the repo's `repo.documents` names. None named: nothing is refused.
use crate::err::Res;
use crate::json::*;
use crate::research::report_folder;
use crate::store::repos::{folder_of, git_out};
use crate::store::settings::lookup::setting;
use crate::store::tasks::Task;
use crate::sync;
use std::collections::{BTreeSet, HashMap};
use std::path::Path;

/// As many files as the refusal names.
const SHOWN: usize = 30;

/// The folders a document may be added in. None: nothing is refused of this task.
pub fn folders_for(t: &Task) -> Vec<String> {
    if sync::tree_of(t).is_empty() { return vec![]; }
    setting("repo.documents", Some(t)).as_array().map(|a| a.iter().map(|f| plain(&text(f))).collect()).unwrap_or_default()
}
pub fn refuse(t: &Task) -> Res<()> {
    let folders = folders_for(t);
    if folders.is_empty() { return Ok(()); }
    let tree = sync::tree_of(t);
    let out: Vec<String> = added(t, Path::new(&tree))?.into_iter().filter(|f| is_document(f) && !folders.iter().any(|d| f.starts_with(&format!("{d}/")))).collect();
    if out.is_empty() { return Ok(()); }
    let mut list: String = out.iter().take(SHOWN).map(|f| format!("\n- {f}")).collect();
    if out.len() > SHOWN { list.push_str(&format!("\n- … and {} more", out.len() - SHOWN)); }
    crate::fail!("Not taken: {} adds a .md or .html file outside {}'s folders for them ({}; repo.documents):{list}\nA report goes in {}/, outside the repo, as index.html or report.md: move it there, take it off the branch and commit that. A page of the product goes in one of those folders. Then report ready again.", t.s("id"), t.s("id").split('/').next().unwrap_or(""), folders.join(", "), report_folder(t).display());
}
/// `./docs/` as `docs`.
fn plain(folder: &str) -> String { folder.trim().trim_start_matches("./").trim_end_matches('/').to_string() }
fn is_document(path: &str) -> bool { let p = path.to_lowercase(); p.ends_with(".md") || p.ends_with(".html") }
/// The files the branch adds, the uncommitted ones the board will commit at the finish line among them. A file is added
/// when it is nowhere in what the branch was made from: main as it last took it in, and where it started if that is not
/// in that main (your checkout's own commits). A moved file is added where it lands.
fn added(t: &Task, tree: &Path) -> Res<BTreeSet<String>> {
    // Each name comes after its tag or its object, never first in what git prints: `git_out` trims that.
    let list = |args: &[&str], of: fn(&str) -> Option<(&str, &str)>| -> Res<Vec<(String, String)>> { Ok(git_out(tree, args)?.split('\0').filter_map(of).map(|(tag, f)| (tag.into(), f.into())).collect()) };
    let files = list(&["ls-files", "-t", "-z", "--cached", "--others", "--deleted", "--exclude-standard"], |e| e.split_once(' '))?;
    let mut here: BTreeSet<String> = files.iter().map(|(_, f)| f.clone()).collect();
    for (_, gone) in files.iter().filter(|(tag, _)| tag == "R") { here.remove(gone); }
    let root = folder_of(t.s("id"));
    // The agent may have taken main in itself since the board last did (`syncedTo`). Never the task's `from`: that may
    // be HEAD, which here is the branch itself.
    let main = sync::known_target(t, &mut HashMap::new());
    let remote = format!("refs/remotes/origin/{}", sync::main_branch(&root, t));
    let bases: Vec<String> = [t.s("syncedTo"), t.s("baseSha"), main.split(' ').next().unwrap_or(""), &remote].into_iter().filter(|f| !f.is_empty()).filter_map(|f| git_out(tree, &["merge-base", f, "HEAD"]).ok()).collect();
    if bases.is_empty() { crate::fail!("{} starts from no commit git can find here, so what its branch adds cannot be told.", t.s("id")); }
    // A base another one holds is out of date: what main took away since is not there any more.
    let last = git_out(tree, &["merge-base", "--independent"].into_iter().chain(bases.iter().map(String::as_str)).collect::<Vec<_>>())?;
    for base in last.lines() {
        for (_, was) in list(&["ls-tree", "-r", "-z", "--full-tree", base], |e| e.split_once('\t'))? { here.remove(&was); }
    }
    Ok(here)
}
