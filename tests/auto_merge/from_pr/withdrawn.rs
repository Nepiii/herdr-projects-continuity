//! Commits taken off the pull request while it goes through (rewound, rewritten, its branch deleted): the board never
//! puts them back, and merges nothing.
use super::*;
use crate::common::agents::ON_PROMPT;

/// Every way the branch at origin can lose its head, as origin's own git does it.
fn losses(w: &World) -> Vec<Vec<String>> {
    let head = git(&w.base.join("origin.git"), &["rev-parse", BRANCH]).trim().to_string();
    let other = git(&author(w), &["commit-tree", &format!("{head}^{{tree}}"), "-p", &format!("{head}~1"), "-m", "rewritten"]).trim().to_string();
    git(&author(w), &["push", "-q", "origin", &format!("{other}:refs/heads/aside")]);
    let r = format!("refs/heads/{BRANCH}");
    vec![vec!["update-ref".into(), r.clone(), format!("{head}~1")], vec!["update-ref".into(), r.clone(), other], vec!["update-ref".into(), "-d".into(), r]]
}
fn there(w: &World) -> String { git(&w.base.join("origin.git"), &["for-each-ref", "--format=%(objectname)", &format!("refs/heads/{BRANCH}")]) }

#[test]
fn whenever_it_happens_nothing_is_put_back_and_nothing_merges() {
    for (way, when) in (0..3).flat_map(|a| ["review", "check", "correction"].map(|b| (a, b))) {
        let w = board(json!({}));
        let first = opened(&w);
        let cmd = losses(&w).swap_remove(way);
        let bare = w.base.join("origin.git");
        let line = cmd.iter().map(|a| format!("'{a}'")).collect::<Vec<_>>().join(" ");
        let (b, d) = (w.base.display().to_string(), bare.display().to_string());
        if when == "check" { checked_with(&format!("test -f {b}/once || {{ touch {b}/once; git --git-dir {d} {line}; }}")); }
        else {
            if when == "correction" { w.script(json!({ "reviewer": [fails()], "worker": [fixes("vm/interventions/tck-1988-02-installation.sh")] })); }
            let go = move || { git(&bare, &cmd.iter().map(String::as_str).collect::<Vec<_>>()); };
            ON_PROMPT.with(|c| *c.borrow_mut() = Some(Box::new(go)));
        }
        let id = taken(&w, &[]);
        let mut t = settle(&id);
        for _ in 0..6 { t = settle(&id); }
        assert!(["failed", "approval"].contains(&t.s("stage")) && t.b("failure"), "{way} {when}: {} {}", t.s("stage"), t.s("msg"));
        assert!(merges(&w).is_empty(), "{way} {when}: {}", gh_log(&w));
        let now = there(&w);
        assert!(now.trim() != first, "{way} {when}");
        if !now.trim().is_empty() { assert!(!git(&w.base.join("origin.git"), &["rev-list", BRANCH]).contains(&first), "{way} {when}: put back"); }
        else { assert_eq!(way, 2, "{when}: only a deleted branch is gone"); }
        if way == 2 { assert!(now.trim().is_empty(), "{when}: made again"); }
    }
}

#[test]
fn once_the_worktree_is_where_the_branch_is_it_goes_through() {
    let w = board(json!({}));
    let first = opened(&w);
    let cmd = losses(&w).swap_remove(0);
    let bare = w.base.join("origin.git");
    ON_PROMPT.with(|c| *c.borrow_mut() = Some(Box::new(move || { git(&bare, &cmd.iter().map(String::as_str).collect::<Vec<_>>()); })));
    let id = taken(&w, &[]);
    let t = until(&id, "failed");
    w.script(json!({ "worker": [{ "git": [["fetch", "-q", "origin"], ["reset", "-q", "--hard", &format!("origin/{BRANCH}")]], "note": "Reset." }] }));
    sw::actions::finish_line::send_failure(t.s("id")).unwrap();
    let head = until(&id, "done").t("reviewedHead");
    assert_eq!(git(&author(&w), &["rev-parse", &format!("{first}~1")]).trim(), head);
    merged_at(&w, &head);
}
