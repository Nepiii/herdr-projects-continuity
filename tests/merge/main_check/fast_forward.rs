//! A pull request fast-forwarded outside the board: the line says that its command may not undo all of it.
use super::*;

#[test]
fn a_pull_request_fast_forwarded_outside_the_board_is_told_as_maybe_not_all_of_it() {
    let w = world_of(json!({ "check.command": FAULT }), true);
    let id = two_commits(&w);
    let t = task(&id);
    let head = git(&w.root, &["rev-parse", t.s("branch")]);
    git(&w.root, &["push", "-q", "origin", &format!("{head}:main")]);
    w.gh_says(json!({ "view": { "state": "MERGED", "headRefOid": head, "mergeCommit": { "oid": head }, "comments": [], "reviews": [], "author": { "login": "me" } } }));
    sw::housekeeping::poll_prs();
    let all = run_all(&id, &asked()[0].1);
    assert!(title(&all[0]).ends_with(&format!(" : git revert {head} (d'autres commits de la PR peuvent rester à annuler)")), "{all:?}");
}
