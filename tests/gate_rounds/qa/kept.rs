//! A conform verdict of an earlier commit (docs/proof-after-merge.md): it stands after a merge of main that changes no
//! file of the branch, compared from the commit the QA saw, and the QA holds the work again once one changed.
use super::*;
use crate::common;
use common::*;
use serde_json::json;
use sw::json::*;

fn main_moves(w: &World, file: &str, text: &str) {
    let p = w.root.join(file);
    std::fs::create_dir_all(p.parent().unwrap()).unwrap();
    std::fs::write(p, text).unwrap();
    git(&w.root, &["add", "-A"]);
    git(&w.root, &["commit", "-qm", "main moves"]);
}
fn resync(w: &World, id: &str) -> Obj { sw::housekeeping::housekeeping(&w.socket, sw::housekeeping::Force::Yes); let mut t = settle(id); for _ in 0..2 { t = settle(id); } t }
fn qas(w: &World) -> usize { started(w).iter().filter(|x| *x == "q").count() }
fn head_of(t: &Obj) -> String { git(std::path::Path::new(t.s("worktree")), &["rev-parse", "HEAD"]).trim().to_string() }
/// A file of 20 lines, so that the branch and main change it apart without a conflict.
fn big(first: &str, last: &str) -> String { format!("{first}\n{}\n{last}\n", (2..20).map(|i| format!("line {i}")).collect::<Vec<_>>().join("\n")) }

#[test]
fn a_merge_of_main_that_changes_no_file_of_the_branch_keeps_the_verdict_and_one_that_does_asks_the_qa_again() {
    for file in ["big.txt", "sous dossier/a b.txt"] {
        let w = itself(json!({ "merge.by": "you" }));
        main_moves(&w, file, &big("line 1", "line 20"));
        // the QA's proof names a file by another spelling: what it says is never read
        let says = json!({ "qa": { "elements": [{ "element": "La tâche", "proof": format!("./{file} et ./other.txt lus"), "status": "conforme" }] } });
        w.script(json!({ "worker": [{ "files": { file: big("TASK", "line 20") }, "commit": "task", "note": "Did." }], "qa": [says.clone(), says] }));
        let id = w.add("Kept");
        delegate(&id);
        let proved = until(&id, "approval").t("reviewedHead");
        assert_eq!(qas(&w), 1);
        main_moves(&w, "other.txt", "x\n");
        let t = resync(&w, &id);
        let head = head_of(&t);
        assert!(head != proved, "{file}: main was merged in");
        assert_eq!((t.at("qa").t("head"), t.at("qa").t("keptFrom"), t.at("qa").at("conform")), (head, proved.clone(), &json!(true)), "{file}: {}", t.at("qa"));
        assert_eq!(qas(&w), 1, "{file}: no QA asked again");
        // main changes, without a conflict, a file of the branch: stale, the QA holds the work again
        main_moves(&w, file, &big("line 1", "MAIN"));
        let t = resync(&w, &id);
        assert_eq!(qas(&w), 2, "{file}: {}", t.at("qa"));
        assert!(t.at("qa").t("keptFrom").is_empty(), "{file}: a new verdict, of its own head");
    }
}

#[test]
fn two_merges_of_main_are_both_held_from_the_commit_the_qa_saw() {
    let w = itself(json!({ "merge.by": "you" }));
    main_moves(&w, "big.txt", &big("line 1", "line 20"));
    w.script(json!({ "worker": [{ "files": { "big.txt": big("TASK", "line 20") }, "commit": "task", "note": "Did." }] }));
    let id = w.add("Two merges");
    delegate(&id);
    let proved = until(&id, "approval").t("reviewedHead");
    main_moves(&w, "first.txt", "first\n");
    let first = resync(&w, &id);
    main_moves(&w, "second.txt", "second\n");
    let second = resync(&w, &id);
    assert_eq!(qas(&w), 1);
    assert!(first.at("qa").s("head") != second.at("qa").s("head"), "two merges, two heads");
    assert_eq!((first.at("qa").s("keptFrom"), second.at("qa").s("keptFrom")), (proved.as_str(), proved.as_str()));
}

#[test]
fn a_kept_verdict_runs_the_repos_qa_command_again_on_the_new_head() {
    let w = itself(json!({ "merge.by": "you", "review.rounds": 0 }));
    main_moves(&w, "expected.txt", "1\n");
    let script = w.base.join("compare.sh");
    std::fs::write(&script, "cmp -s f.txt expected.txt\n").unwrap();
    let id = planned(&w, "# Ticket\nCS1 : f.txt reproduit le contenu de expected.txt.\n", &[]);
    sw::store::settings::change::set_value("qa.command", &json!(format!("sh {}", script.display())), &sw::store::settings::lookup::Scope::repo("proj")).unwrap();
    let matrix = json!({ "qa": { "elements": [{ "element": "CS1", "proof": "cmp -s f.txt expected.txt : 0", "status": "conforme" }], "files": [{ "path": "f.txt", "element": "CS1" }] } });
    w.script(json!({ "worker": [work(1)], "qa": [matrix.clone(), matrix] }));
    delegate(&id);
    let proved = until(&id, "approval").t("reviewedHead");
    main_moves(&w, "unrelated.txt", "x\n");
    assert_eq!(resync(&w, &id).at("qa").s("keptFrom"), proved);
    assert_eq!(qas(&w), 1);
    // expected.txt is no file of the branch: the verdict would be carried, but the repo's command fails on the new head
    main_moves(&w, "expected.txt", "2\n");
    let t = resync(&w, &id);
    // the QA is information (docs/qa.md): the verdict says so, it blocks nothing
    assert!(t.at("qa").s("keptFrom").is_empty() && !t.at("qa").b("conform"), "{}", t.at("qa"));
}

#[test]
fn successive_merges_are_compared_from_the_commit_the_qa_saw() {
    // PRJ-75's reviewer: main first brings f.txt as the branch has it, then changes it; from the head between the two,
    // f.txt is no file of the branch any more, from the commit the QA saw it is one
    let w = itself(json!({ "merge.by": "you", "review.rounds": 0 }));
    let id = planned(&w, "# Ticket\nCS1 : le fichier f.txt contient 1.\n", &[]);
    let mine = json!({ "files": { "f.txt": "1\n", "feature.txt": "nouveau\n" }, "commit": "task", "note": "Did." });
    w.script(json!({ "worker": [mine], "qa": [rows(&[("CS1", "lecture : 1", "conforme")]), rows(&[("CS1", "lecture : 2", "différent")])] }));
    delegate(&id);
    let proved = until(&id, "approval").at("qa").t("head");
    main_moves(&w, "f.txt", "1\n");
    let first = resync(&w, &id);
    assert_eq!((qas(&w), first.at("qa").s("keptFrom")), (1, proved.as_str()));
    main_moves(&w, "f.txt", "2\n");
    let last = resync(&w, &id);
    let (tree, head) = (std::path::Path::new(last.s("worktree")), head_of(&last));
    assert_eq!(read(&tree.join("f.txt")), "2\n");
    assert!(sw::proof_at::holds(tree, first.at("qa").s("head"), &head, last.s("syncedTo")).is_ok(), "from the head between, it would be kept");
    assert!(sw::proof_at::holds(tree, &proved, &head, last.s("syncedTo")).is_err(), "from the commit the QA saw it is stale");
    assert_eq!(qas(&w), 2, "{}", last.at("qa"));
    assert!(last.at("qa").s("keptFrom").is_empty() && !last.at("qa").b("conform"), "{}", last.at("qa"));
}

/// PRJ-75's regression: the proof names `expected` with `./` (`said`), then two merges of main, the second changing
/// `expected`. What the proof says is never read: only whether `expected` is a file of the branch counts. The QA runs.
fn two_merges_then_main_changes_what_the_proof_names(expected: &str, said: &str, of_the_branch: bool) -> usize {
    let w = itself(json!({ "merge.by": "you", "review.rounds": 0 }));
    main_moves(&w, expected, &big("line 1", "line 20"));
    let mut files = json!({ "f.txt": "1\n" });
    if of_the_branch { files[expected] = json!(big("TASK", "line 20")); }
    let says = json!({ "qa": { "elements": [{ "element": "La tâche", "proof": format!("cmp -s f.txt {said} : 0"), "status": "conforme" }] } });
    w.script(json!({ "worker": [{ "files": files, "commit": "task", "note": "Did." }], "qa": [says.clone(), says] }));
    let id = w.add("Named");
    delegate(&id);
    let proved = until(&id, "approval").t("reviewedHead");
    main_moves(&w, "unrelated.txt", "x\n");
    assert_eq!(resync(&w, &id).at("qa").s("keptFrom"), proved, "{said}: the first merge touches nothing of the branch");
    main_moves(&w, expected, &big("line 1", "MAIN"));
    let t = resync(&w, &id);
    let kept = t.at("qa").s("keptFrom") == proved;
    assert_eq!((kept, t.at("qa").b("conform")), (!of_the_branch, true), "{said}: {}", t.at("qa"));
    qas(&w)
}

#[test]
fn a_proof_naming_dot_slash_expected_txt_is_stale_only_when_main_changes_a_file_of_the_branch() {
    assert_eq!(two_merges_then_main_changes_what_the_proof_names("expected.txt", "./expected.txt", true), 2, "a file of the branch: the QA again");
    assert_eq!(two_merges_then_main_changes_what_the_proof_names("expected.txt", "./expected.txt", false), 1, "no file of the branch: kept (A1)");
}

#[test]
fn a_proof_naming_dot_slash_expected_data_txt_is_stale_only_when_main_changes_a_file_of_the_branch() {
    assert_eq!(two_merges_then_main_changes_what_the_proof_names("expected data.txt", "./expected data.txt", true), 2, "a file of the branch: the QA again");
    assert_eq!(two_merges_then_main_changes_what_the_proof_names("expected data.txt", "./expected data.txt", false), 1, "no file of the branch: kept (A1)");
}
