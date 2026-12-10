//! verify's output of an earlier commit of the branch (docs/proof-after-merge.md): it stands after a merge of main that
//! touches none of the branch's files, and is stale, so the task waits, once a file of the branch changed since.
use super::*;

/// A check that leaves verify's output once only: for the first head it runs on.
fn once() -> Value {
    let out = json!({ "lignes": [], "sansValidation": [] });
    json!({ "merge.by": "you", "check.command": format!("test -f $HOME/v/once || {{ mkdir -p $HOME/v && echo '{out}' > $HOME/v/$(git rev-parse HEAD).json && touch $HOME/v/once; }}") })
}
fn proved(w: &World) -> Obj {
    declare(w, Some("@montants lignes compte,mois\n@vide sansValidation ligne touchée sans validation\n@verify ~/v\n"));
    let t = goes(w, NONE_CHANGES, "f.txt", &[]);
    assert_eq!((t.s("stage"), t.at("risk").s("class")), ("approval", "ordinaire"), "{}", t.at("risk"));
    t
}

#[test]
fn a_merge_of_main_that_touches_no_file_of_the_branch_keeps_verifys_output() {
    let w = kept(once());
    let t = proved(&w);
    let first = t.t("reviewedHead");
    on_main(&w, "other.txt", "x\n");
    approve(t.s("id"), None, false).unwrap();
    let t = settle(t.s("id"));
    merged(&t);
    assert!(t.at("risk").s("head") != first, "classed on the merged head");
    assert!(strings(t.at("risk").at("proofs")).iter().any(|p| p.ends_with(&format!("{first}.json"))), "{}", t.at("risk"));
}

#[test]
fn a_file_of_the_branch_changed_since_makes_verifys_output_stale() {
    let w = kept(once());
    let t = proved(&w);
    let tree = std::path::PathBuf::from(t.s("worktree"));
    std::fs::write(tree.join("f.txt"), "v2\n").unwrap();
    git(&tree, &["commit", "-qam", "v2"]);
    approve(t.s("id"), None, false).unwrap();
    let t = settle(t.s("id"));
    waits(&w, &t, "verify");
    assert!(t.at("risk").at("criteria")[0].s("text").contains("périmée"), "{}", t.at("risk"));
}

#[test]
fn main_changing_a_file_of_the_branch_makes_verifys_output_stale() {
    let w = kept(once());
    let big = |first: &str, last: &str| format!("{first}\n{}\n{last}\n", (2..20).map(|i| format!("line {i}")).collect::<Vec<_>>().join("\n"));
    declare(&w, Some("@montants lignes compte,mois\n@vide sansValidation ligne touchée sans validation\n@verify ~/v\n"));
    on_main(&w, "sous dossier/a b.txt", &big("line 1", "line 20"));
    w.script(json!({ "worker": [{ "files": { "sous dossier/a b.txt": big("TASK", "line 20") }, "commit": "v1", "note": "Did v1." }] }));
    let id = add(&w, NONE_CHANGES, &[]);
    delegate(&id);
    assert_eq!(settle(&id).at("risk").s("class"), "ordinaire");
    on_main(&w, "sous dossier/a b.txt", &big("line 1", "MAIN"));
    approve(&id, None, false).unwrap();
    let t = settle(&id);
    waits(&w, &t, "verify");
    let said = t.at("risk").at("criteria")[0].t("text");
    assert!(said.contains("périmée") && said.contains("sous dossier/a b.txt"), "{said}");
}
