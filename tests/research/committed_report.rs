//! A committed report at `report --state ready`: with `repo.documents` set for the repo, a branch that adds a `.md` or
//! `.html` file outside those folders is refused, told where a report goes; with none set nothing is refused.
use crate::common;
use common::*;
use serde_json::json;
use std::path::{Path, PathBuf};
use sw::actions::filing::{report, Report};
use sw::json::*;

/// A world whose repo holds a page outside the folders, and whose `repo.documents` is this (Null: not set).
fn documents(folders: Value) -> World {
    let settings = if folders.is_null() { json!({}) } else { json!({ "repos": { "proj": { "repo": { "documents": folders } } } }) };
    let w = world_with(Opts { repo: true, origin: true, settings, ..Default::default() });
    put(&w.root, "README.md", "one\n");
    git(&w.root, &["add", "-A"]); git(&w.root, &["commit", "-qm", "a page"]); git(&w.root, &["push", "-q"]);
    w
}
fn put(tree: &Path, path: &str, text: &str) { let f = tree.join(path); std::fs::create_dir_all(f.parent().unwrap()).unwrap(); std::fs::write(f, text).unwrap(); }
fn commit(tree: &Path) { git(tree, &["add", "-A"]); git(tree, &["commit", "-qm", "work"]); }
/// A task whose agent works on, and its worktree.
fn working(w: &World) -> (String, PathBuf) {
    w.script(json!({ "worker": [{ "files": { "f.txt": "v1\n" }, "commit": "v1", "ready": false, "note": null }] }));
    let id = w.add("Writes a report");
    delegate(&id);
    let tree = PathBuf::from(settle(&id).t("worktree"));
    assert!(tree.join("f.txt").exists());
    (id, tree)
}
fn say_ready(id: &str) -> Result<(), String> { report(id, Report { state: "ready".into(), own: "agent", ..Default::default() }).map(|_| ()).map_err(|e| e.msg) }
/// What `ready` says of a branch that adds this one file, committed.
fn adds(folders: Value, path: &str) -> Result<(), String> {
    let w = documents(folders);
    let (id, tree) = working(&w);
    put(&tree, path, "<h1>Found</h1>\n"); commit(&tree);
    say_ready(&id)
}

#[test]
fn a_branch_that_adds_a_report_at_the_root_is_refused_and_told_where_a_report_goes() {
    let w = documents(json!(["docs"]));
    let (id, tree) = working(&w);
    put(&tree, "rapport.md", "# Rapport\n"); commit(&tree);
    let why = say_ready(&id).expect_err("ready was taken");
    assert!(why.contains("rapport.md"), "{why}");
    let place = sw::store::files::reports_dir().join("proj").join("1");
    assert!(why.contains(&place.display().to_string()), "{why}");
    assert!(!task(&id).b("ready"), "nothing was reported");
    // Moved to the task's report folder, it is taken.
    git(&tree, &["rm", "-q", "rapport.md"]); commit(&tree);
    say_ready(&id).unwrap();
    assert!(task(&id).b("ready"));
}

#[test]
fn a_real_committed_report_is_refused_outside_the_folders() {
    // herdr-projects de60cd61 (#23), "Report only, no key is changed", and d04e47e4 (#85), a one-off research report.
    for path in ["docs/keybindings-review.md", "docs/archive/agents-research.md"] { assert!(adds(json!(["skill"]), path).is_err(), "{path}"); }
}

#[test]
fn a_page_added_in_one_of_the_folders_is_taken() {
    for folders in [json!(["docs"]), json!(["./docs/"]), json!("skill, docs"), json!(["docs/deep"])] { adds(folders.clone(), "docs/deep/page.md").unwrap_or_else(|e| panic!("{folders}: {e}")); }
}

#[test]
fn a_page_that_was_there_may_change_outside_the_folders() {
    let w = documents(json!(["docs"]));
    let (id, tree) = working(&w);
    put(&tree, "README.md", "two\n"); commit(&tree);
    say_ready(&id).unwrap();
}

#[test]
fn a_repo_with_no_folders_set_refuses_nothing() {
    for folders in [Value::Null, json!("none")] { adds(folders.clone(), "rapport.md").unwrap_or_else(|e| panic!("{folders}: {e}")); }
}

#[test]
fn the_name_is_read_whole() {
    for path in ["docs-old/page.md", "Rapport.MD", "rapport.HTML", "sub/été à relire.md", "sub/docs/page.md"] { assert!(adds(json!(["docs"]), path).is_err(), "{path}"); }
    for path in ["notes.txt", "page.mdx", "md"] { adds(json!(["docs"]), path).unwrap_or_else(|e| panic!("{path}: {e}")); }
}

#[test]
fn a_report_not_committed_yet_is_refused_too() {
    let w = documents(json!(["docs"]));
    let (id, tree) = working(&w);
    // The board commits what the agent leaves: untracked, then staged.
    put(&tree, "rapport.md", "# Rapport\n");
    assert!(say_ready(&id).is_err(), "untracked");
    git(&tree, &["add", "rapport.md"]);
    assert!(say_ready(&id).is_err(), "staged");
    // Committed, then taken away and not committed yet: the board's commit takes it away.
    commit(&tree);
    std::fs::remove_file(tree.join("rapport.md")).unwrap();
    say_ready(&id).unwrap();
}

#[test]
fn a_refused_ready_takes_the_one_before_it_away() {
    let w = documents(json!(["docs"]));
    let (id, tree) = working(&w);
    say_ready(&id).unwrap();
    put(&tree, "rapport.md", "# Rapport\n");
    assert!(say_ready(&id).is_err());
    assert!(!task(&id).b("ready"), "its stop would finish the work with the report in it");
}

#[test]
fn a_page_moved_is_added_where_it_lands() {
    let w = documents(json!(["docs"]));
    let (id, tree) = working(&w);
    git(&tree, &["mv", "README.md", "rapport.md"]); commit(&tree);
    assert!(say_ready(&id).is_err());
    git(&tree, &["mv", "rapport.md", "page.md"]);
    std::fs::create_dir_all(tree.join("docs")).unwrap();
    git(&tree, &["mv", "page.md", "docs/page.md"]); commit(&tree);
    say_ready(&id).unwrap();
}

#[test]
fn a_page_main_brought_is_not_the_branchs() {
    let w = documents(json!(["docs"]));
    let (id, tree) = working(&w);
    put(&w.root, "GLOSSARY.md", "main's\n"); commit(&w.root); git(&w.root, &["push", "-q"]);
    // The agent takes main in itself.
    git(&tree, &["fetch", "-q", "origin"]); git(&tree, &["merge", "-q", "--no-edit", "origin/main"]);
    assert!(tree.join("GLOSSARY.md").exists());
    say_ready(&id).unwrap();
    put(&tree, "rapport.md", "# Rapport\n"); commit(&tree);
    assert!(say_ready(&id).unwrap_err().contains("rapport.md"));
}

#[test]
fn main_taken_in_without_a_remote_is_not_the_branchs_either() {
    let w = world_with(Opts { repo: true, settings: json!({ "repos": { "proj": { "repo": { "documents": ["docs"] } } } }), ..Default::default() });
    let (id, tree) = working(&w);
    put(&w.root, "GLOSSARY.md", "main's\n"); commit(&w.root);
    git(&tree, &["merge", "-q", "--no-edit", "main"]);
    say_ready(&id).unwrap();
}

#[test]
fn a_task_started_from_your_checkout_is_held_to_it_too() {
    let set = json!({ "proj": { "repo": { "documents": ["docs"] } } });
    for (origin, from) in [(false, "main"), (false, "here"), (true, "here")] {
        let w = world_with(Opts { repo: true, origin, settings: json!({ "repos": set, "workspace": { "from": from } }), ..Default::default() });
        // What your checkout has and the remote has not is not the branch's.
        put(&w.root, "GLOSSARY.md", "yours\n"); commit(&w.root);
        let (id, tree) = working(&w);
        say_ready(&id).unwrap_or_else(|e| panic!("origin {origin}, from {from}: {e}"));
        for path in ["rapport.md", "rapport.html"] {
            put(&tree, path, "x\n"); commit(&tree);
            let why = say_ready(&id).expect_err(&format!("{path}, origin {origin}, from {from}"));
            assert!(why.contains(path) && !why.contains("GLOSSARY.md"), "{why}");
        }
    }
}

#[test]
fn your_checkouts_commits_and_the_main_taken_in_are_both_not_the_branchs() {
    let w = world_with(Opts { repo: true, origin: true, settings: json!({ "repos": { "proj": { "repo": { "documents": ["docs"] } } }, "workspace": { "from": "here" } }), ..Default::default() });
    git(&w.root, &["switch", "-qc", "feature"]);
    put(&w.root, "MINE.md", "yours\n"); commit(&w.root);
    let (id, tree) = working(&w);
    git(&w.root, &["switch", "-q", "main"]);
    put(&w.root, "GLOSSARY.md", "main's\n"); commit(&w.root); git(&w.root, &["push", "-q"]);
    git(&tree, &["fetch", "-q", "origin"]); git(&tree, &["merge", "-q", "--no-edit", "origin/main"]);
    say_ready(&id).unwrap();
    put(&tree, "rapport.md", "x\n");
    assert!(say_ready(&id).is_err());
}

#[test]
fn a_page_main_took_away_and_the_branch_brings_back_is_added() {
    let w = documents(json!(["docs"]));
    let (id, tree) = working(&w);
    git(&w.root, &["rm", "-q", "README.md"]); commit(&w.root); git(&w.root, &["push", "-q"]);
    git(&tree, &["fetch", "-q", "origin"]); git(&tree, &["merge", "-q", "--no-edit", "origin/main"]);
    say_ready(&id).unwrap();
    put(&tree, "README.md", "back\n"); commit(&tree);
    assert!(say_ready(&id).unwrap_err().contains("README.md"));
}

#[test]
fn a_name_that_starts_with_a_space_is_another_file() {
    let w = documents(json!(["docs"]));
    let (id, tree) = working(&w);
    put(&tree, " README.md", "x\n");
    assert!(say_ready(&id).is_err(), "untracked");
    commit(&tree);
    assert!(say_ready(&id).is_err(), "committed");
    std::fs::remove_file(tree.join(" README.md")).unwrap();
    say_ready(&id).unwrap();
}

#[test]
fn the_refusal_names_a_few_and_counts_the_rest() {
    let w = documents(json!(["docs"]));
    let (id, tree) = working(&w);
    for n in 10..45 { put(&tree, &format!("r{n}.md"), "x\n"); }
    commit(&tree);
    let why = say_ready(&id).unwrap_err();
    assert!(why.contains("r39.md") && !why.contains("r40.md") && why.contains("… and 5 more"), "{why}");
}

#[test]
fn the_folders_are_one_repos_own_and_never_the_repos_files() {
    use sw::store::settings::{change::set_value, lookup::{setting, Scope}};
    let w = world_with(Opts { repo: true, repo_settings: Some(json!({ "repo": { "documents": ["."] } })), ..Default::default() });
    let id = w.add("One");
    assert_eq!(setting("repo.documents", Some(&task(&id))), json!("none"), "the repo's file cannot set it");
    for scope in [Scope::you(), Scope::task(&task(&id))] {
        let why = set_value("repo.documents", &json!("docs"), &scope).map(|_| ()).unwrap_err().msg;
        assert!(why.contains("repo.documents is one repo's own") && !why.contains(".herdr-projects.json"), "{why}");
    }
    set_value("repo.documents", &json!("docs, skill"), &Scope::repo("proj")).unwrap();
    assert_eq!(setting("repo.documents", Some(&task(&id))), json!(["docs", "skill"]));
}
