//! A `.git` git itself does not take for a repo (an empty folder, left above by some program): the folders below it
//! are in no repo, and it hides no real repo further up.
use crate::common;
use common::*;
use std::path::Path;
use sw::json::*;
use sw::store::repos::{can_worktree, git_root, is_repo, primary_root, repo_of};

fn git_says(d: &Path) -> Option<String> { worktrees::git(d, &["rev-parse", "--show-toplevel"]).ok() }

#[test]
fn a_folder_below_an_empty_git_folder_is_in_no_repo_and_its_task_works_in_place() {
    let w = world();
    std::fs::create_dir(w.base.join(".git")).unwrap();
    let notes = w.base.join("notes");
    std::fs::create_dir(&notes).unwrap();
    assert_eq!(git_says(&notes), None);
    assert_eq!((git_root(&notes), primary_root(&notes)), (notes.clone(), notes.clone()));
    assert!(!is_repo(&notes) && !can_worktree(&notes));
    assert_eq!(repo_of(&notes).unwrap(), ("notes".into(), notes.clone()));
    // The folder that holds it is in no repo either.
    assert!(!is_repo(&w.base) && !can_worktree(&w.base));
    // The repo beside it stays one.
    assert!(is_repo(&w.root) && can_worktree(&w.root));
    w.script(serde_json::json!({ "worker": [{ "files": { "hello.txt": "hello" }, "note": "Done." }] }));
    let id = sw::actions::filing::add(&notes, "Write a note", Default::default()).unwrap().t("id");
    delegate(&id);
    let t = settle(&id);
    assert_ne!(t.s("stage"), "failed", "{}", t.at("failure"));
    assert!(notes.join("hello.txt").exists() && !t.b("worktree"));
}

#[test]
fn an_empty_git_folder_inside_a_repo_hides_nothing_of_it() {
    let w = world();
    let sub = w.root.join("sub").join("deep");
    std::fs::create_dir_all(sub.join(".git")).unwrap();
    assert_eq!(git_says(&sub), Some(w.root_str()));
    assert_eq!(git_root(&sub), w.root);
    assert!(is_repo(&sub) && can_worktree(&sub));
}

/// Git is the judge: for each `.git` folder, whether it makes a repo of its folder is what git says.
#[test]
fn a_git_folder_makes_a_repo_where_git_says_so() {
    let w = world();
    let oid = git(&w.root, &["rev-parse", "HEAD"]);
    type Change<'a> = &'a dyn Fn(&Path);
    let head = |s: &'static str| move |g: &Path| std::fs::write(g.join("HEAD"), s).unwrap();
    let cases: [(&str, bool, Change); 15] = [
        ("as made", true, &|_| ()),
        ("detached", true, &|g| std::fs::write(g.join("HEAD"), format!("{oid}\n")).unwrap()),
        ("a HEAD of blanks then a ref", true, &head("ref: \t refs/heads/x\n")),
        ("a HEAD whose branch is not UTF-8", true, &|g| std::fs::write(g.join("HEAD"), b"ref: refs/heads/\xe9\n").unwrap()),
        ("a HEAD with no blank", true, &head("ref:refs/heads/x\n")),
        ("a HEAD that is a link", true, &|g| { std::fs::remove_file(g.join("HEAD")).unwrap(); std::os::unix::fs::symlink("refs/heads/none", g.join("HEAD")).unwrap() }),
        ("a HEAD linked elsewhere", false, &|g| { std::fs::remove_file(g.join("HEAD")).unwrap(); std::os::unix::fs::symlink("nowhere", g.join("HEAD")).unwrap() }),
        ("kept with another repo's history", true, &|g| { for d in ["objects", "refs"] { std::fs::remove_dir_all(g.join(d)).unwrap() } std::fs::write(g.join("commondir"), format!("{}\n", w.root.join(".git").display())).unwrap() }),
        ("no HEAD", false, &|g| std::fs::remove_file(g.join("HEAD")).unwrap()),
        ("an empty HEAD", false, &head("")),
        ("a HEAD of other words", false, &head("hello\n")),
        ("a HEAD outside refs", false, &head("ref: elsewhere\n")),
        ("half a commit", false, &head("0123456789abcdef\n")),
        ("no objects", false, &|g| std::fs::remove_dir_all(g.join("objects")).unwrap()),
        ("no refs", false, &|g| std::fs::remove_dir_all(g.join("refs")).unwrap()),
    ];
    for (i, (what, takes, change)) in cases.iter().enumerate() {
        let d = w.base.join(format!("case-{i}"));
        std::fs::create_dir(&d).unwrap();
        git(&d, &["init", "-q", "-b", "main"]);
        change(&d.join(".git"));
        assert_eq!(git_says(&d).is_some(), *takes, "git, {what}");
        assert_eq!(is_repo(&d), *takes, "the board, {what}");
    }
}

/// A repo at `whole` with a folder inside it, its git folder changed by `change`.
fn nested(w: &World, name: &str, change: impl Fn(&Path)) -> (std::path::PathBuf, std::path::PathBuf) {
    let d = w.base.join(name);
    let sub = d.join("nested");
    std::fs::create_dir_all(&sub).unwrap();
    git(&d, &["init", "-q", "-b", "main"]);
    change(&d.join(".git"));
    (d, sub)
}
/// Variables of git's for one test, taken away again whatever it ends with.
struct Vars(Vec<&'static str>);
fn vars(v: &[(&'static str, String)]) -> Vars { for (k, x) in v { unsafe { std::env::set_var(k, x) } } Vars(v.iter().map(|x| x.0).collect()) }
impl Drop for Vars { fn drop(&mut self) { for k in &self.0 { unsafe { std::env::remove_var(k) } } } }

#[test]
fn a_shared_history_is_found_under_the_very_name_git_reads_spaces_and_all() {
    let w = world();
    for (i, (name, end)) in [("history ", ""), ("history ", "\n"), ("history\t", "\n"), ("history", "\r\n"), ("history", "\n\n")].iter().enumerate() {
        let (d, sub) = nested(&w, &format!("common-{i}"), |g| {
            let h = g.parent().unwrap().join(name);
            std::fs::create_dir(&h).unwrap();
            for f in ["objects", "refs", "config"] { std::fs::rename(g.join(f), h.join(f)).unwrap() }
            std::fs::write(g.join("commondir"), format!("../{name}{end}")).unwrap();
        });
        assert_eq!(git_says(&sub), Some(d.display().to_string()), "git, {name:?}{end:?}");
        assert_eq!(git_root(&sub), d, "the board, {name:?}{end:?}");
        assert!(is_repo(&sub) && can_worktree(&sub));
    }
}

#[test]
fn the_folders_git_is_told_of_by_its_variables_are_the_ones_looked_at() {
    let w = world();
    // objects kept elsewhere, named whole or from the folder git is run in
    let (d, sub) = nested(&w, "external", |g| std::fs::rename(g.join("objects"), w.base.join("kept")).unwrap());
    assert_eq!((git_says(&sub), is_repo(&sub)), (None, false));
    for at in [w.base.join("kept").display().to_string(), "../../kept".into()] {
        let _v = vars(&[("GIT_OBJECT_DIRECTORY", at.clone())]);
        assert_eq!(git_says(&sub), Some(d.display().to_string()), "git, {at}");
        assert_eq!(git_root(&sub), d, "the board, {at}");
        assert!(is_repo(&sub));
    }
    for at in [w.base.join("gone").display().to_string(), String::new()] {
        let _v = vars(&[("GIT_OBJECT_DIRECTORY", at.clone())]);
        assert_eq!((git_says(&w.root), is_repo(&w.root)), (None, false), "{at:?}");
    }
    // and the folder the history is shared from
    let (d, sub) = nested(&w, "shared", |g| for f in ["objects", "refs"] { std::fs::remove_dir_all(g.join(f)).unwrap() });
    for at in [w.root.join(".git").display().to_string(), "../../proj/.git".into()] {
        let _v = vars(&[("GIT_COMMON_DIR", at.clone())]);
        assert_eq!(git_says(&sub), Some(d.display().to_string()), "git, {at}");
        assert_eq!(git_root(&sub), d, "the board, {at}");
    }
    let _v = vars(&[("GIT_COMMON_DIR", String::new())]);
    assert_eq!((git_says(&w.root), is_repo(&w.root)), (None, false));
}
