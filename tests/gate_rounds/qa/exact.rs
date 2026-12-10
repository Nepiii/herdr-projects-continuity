//! The fidelity QA: its comment is tried three times, and paths are read exactly as git has them.
use super::*;
use crate::common;
use common::*;
use serde_json::json;
use sw::json::*;

#[test]
fn the_comment_of_the_verdict_is_tried_again_and_without_it_the_task_says_so_and_merges() {
    // the review's comment is off (nothing is reviewed): the first `pr comment` is the QA's
    for (fails, want) in [(2, "done"), (3, "done")] {
        let w = world_with(Opts { repo: true, origin: true, settings: json!({ "merge.by": "itself", "review.when": "never" }), ..Default::default() });
        w.gh_says(json!({ "commentFail": fails, "origin": w.base.join("origin.git").display().to_string() }));
        w.script(json!({ "worker": [work(1)] }));
        let id = w.add("Comment");
        delegate(&id);
        let t = until(&id, want);
        assert_eq!(gh_log(&w).matches("pr comment").count(), 3);
        assert!(gh_log(&w).contains("pr merge"));
        assert_eq!(t.at("qa").s("commentError").contains("HTTP 502"), fails == 3, "{}", t.at("qa"));
        assert!(t.at("qa").b("conform"));
    }
}

#[test]
fn the_paths_of_the_diff_and_of_the_plans_copies_are_read_exactly_as_git_has_them() {
    for name in [" f.txt", "f.txt ", "\tf.txt", "f.txt\n", " "] {
        let w = itself(json!({ "merge.by": "you", "review.rounds": 0 }));
        let one = json!({ "files": [{ "path": name.trim(), "element": "La tâche" }] });
        let mine = json!({ "files": { name: "1\n" }, "commit": "v1", "note": "Did." });
        w.script(json!({ "worker": [mine.clone()], "qa": [{ "qa": one.clone() }, { "qa": one }] }));
        let id = w.add("Exact");
        delegate(&id);
        assert!(until(&id, "approval").at("qa").s("error").contains("is in the diff and not in the matrix"), "{name:?}");
        w.script(json!({ "worker": [mine], "qa": [{ "qa": { "files": [{ "path": name, "element": "La tâche" }] } }] }));
        let id = w.add("Listed");
        delegate(&id);
        assert!(until(&id, "approval").at("qa").b("conform"), "{name:?}");
    }
    // a copy of the plan in a folder named so
    let w = itself(json!({ "merge.by": "you", "review.rounds": 0 }));
    std::fs::create_dir_all(w.root.join(" x")).unwrap();
    std::fs::write(w.root.join(" x/prd.md"), PRD).unwrap(); git(&w.root, &["add", "-A"]); git(&w.root, &["commit", "-qm", "copy"]);
    w.script(json!({ "worker": [{ "files": { " x/prd.md": PRD.replace("montant", "nom") }, "commit": "v1", "note": "Did." }], "qa": [rows(&[("CS1", "vu", "conforme")])] }));
    let id = planned(&w, PRD, &[]);
    delegate(&id);
    let t = until(&id, "approval");
    assert!(text(&t.at("qa").arr("gaps")[0]).starts_with("plan modifié"), "{}", t.at("qa"));
}

#[test]
fn fidelity_review_requires_a_row_for_a_changed_ignored_submodule_pointer() {
    // whatever the setting that hides it: the repo's .gitmodules, the checkout's own config, for all or this one
    for hidden in ["file", "diff", "own"] {
        let w = itself(json!({ "merge.by": "you", "review.rounds": 0 }));
        let first = git(&w.root, &["rev-parse", "HEAD"]);
        let ignore = if hidden == "file" { "\tignore = all\n" } else { "" };
        std::fs::write(w.root.join(".gitmodules"), format!("[submodule \"sub\"]\n\tpath = sub\n\turl = ./sub\n{ignore}")).unwrap();
        git(&w.root, &["add", "-A"]);
        git(&w.root, &["update-index", "--add", "--cacheinfo", &format!("160000,{first},sub")]);
        git(&w.root, &["commit", "-qm", "sub"]);
        if hidden == "diff" { git(&w.root, &["config", "diff.ignoreSubmodules", "all"]); }
        if hidden == "own" { git(&w.root, &["config", "submodule.sub.ignore", "all"]); }
        let next = git(&w.root, &["rev-parse", "HEAD"]);
        let mine = json!({ "git": [["update-index", "--cacheinfo", format!("160000,{next},sub")], ["commit", "-qm", "pointer"]], "files": { "f.txt": "1\n" }, "commit": "v1", "note": "Did." });
        let one = json!({ "files": [{ "path": "f.txt", "element": "La tâche" }] });
        w.script(json!({ "worker": [mine], "qa": [{ "qa": one.clone() }, { "qa": one }] }));
        let id = w.add("Pointer");
        delegate(&id);
        let t = until(&id, "approval");
        assert!(git(std::path::Path::new(t.s("worktree")), &["ls-tree", "HEAD", "sub"]).contains(next.trim()), "{hidden}: the pointer moved");
        assert!(t.at("qa").s("error").contains("sub is in the diff and not in the matrix"), "{hidden}: {}", t.at("qa"));
    }
}
