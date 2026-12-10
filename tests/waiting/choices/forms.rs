//! A choice's line in its forms (the task's id or its short key, any letter case, after a blank line before what an
//! agent's program adds), a commit brought back by a merge `-s ours` beside its amended copy, and a choice reported
//! again that stays one choice (NOTE-22).
use super::*;

const TAIL: &str = "\n\nCo-Authored-By: Claude <noreply@anthropic.com>\nClaude-Session: https://claude.ai/x";

#[test]
fn the_id_the_key_and_any_letter_case_name_the_choice_also_with_a_blank_line_before_the_programs_lines() {
    let w = world();
    let (id, tree) = as_agent(&w);
    let key = short(&id);
    assert_ne!(key, id, "the repo has a key");
    let forms = [format!("Choix: {id}#1"), format!("Choix: {key}#1"), format!("choix: {}#1", key.to_lowercase()), format!("CHOIX: {}#1", id.to_uppercase())];
    for (i, form) in forms.iter().enumerate() {
        let sha = commit(&tree, &format!("f{i}.md"), &format!("One\n\n{form}{TAIL}"));
        note(&id, &["--commit", &sha]);
        assert_eq!(noted(&id).len(), 1, "{form}: the same choice");
        ready_passes(&id);
        git(&tree, &["reset", "-q", "--hard", "HEAD~1"]);
    }
    in_pane(&w, "");
}

#[test]
fn note_22_an_amended_commit_and_its_first_one_brought_back_by_a_merge_ours_pass_and_a_double_goes() {
    let w = world();
    let (id, tree) = as_agent(&w);
    let key = short(&id);
    commit(&tree, "base.md", "Base");
    // Choice 1, with the id; then amended, with the key; the first one merged back with `-s ours`.
    let first = commit(&tree, "champ.md", &format!("Champ\n\nChoix: {id}#1{TAIL}"));
    note(&id, &["--commit", &first]);
    git(&tree, &["commit", "-q", "--amend", "-m", &format!("Champ\n\nChoix: {key}#1{TAIL}")]);
    let amended = git(&tree, &["rev-parse", "HEAD"]);
    commit(&tree, "more.md", "More");
    git(&tree, &["merge", "-q", "-s", "ours", &first, "-m", "Bring back the first commit"]);
    ready_passes(&id);
    // The double as an older board made it: choice 2, with the amended commit.
    sw::store::tasks::patch(&id, |t| {
        let mut all = t.arr("choix").to_vec();
        let mut two = all[0].clone(); two["n"] = json!(2); two["commit"] = json!(amended); two["question"] = json!("Other words");
        all.push(two); t.put("choix", all); t.put("choixBranch", json!([1, 2]));
    }).unwrap();
    let why = refused(&["report", &id, "--state", "ready", "--msg", "Done."]);
    assert!(why.contains("choice 1") && why.contains("--choix"), "{why}");
    // Choice 1 reported again with the amended commit: the double goes, the branch is as it was.
    let head = git(&tree, &["rev-parse", "HEAD"]);
    let said = ok(&["report", &id, "--choix", "--question", "Q", "--option", "O", "--pourquoi", "P", "--preuve", "E", "--commit", &amended]);
    assert!(said.contains("choice 1 noted") && said.contains("Choice 2"), "{said}");
    assert_eq!(noted(&id).iter().map(|c| (c.i("n"), c.t("commit"))).collect::<Vec<_>>(), vec![(1, amended.clone())]);
    assert_eq!(task(&id).arr("choixBranch"), &vec![json!(1)]);
    ready_passes(&id);
    assert_eq!(git(&tree, &["rev-parse", "HEAD"]), head);
    // Not the same change: two commits, refused.
    commit(&tree, "other.md", &format!("Other\n\nChoix: {id}#1"));
    assert!(refused(&["report", &id, "--state", "ready", "--msg", "Done."]).contains("2 commits"));
    in_pane(&w, "");
}

#[test]
fn a_choice_reported_again_for_its_number_or_with_the_same_words_is_updated_not_doubled() {
    let w = world();
    let (id, tree) = as_agent(&w);
    let sha = commit(&tree, "a.md", &format!("One\n\nChoix: {id}#1"));
    note(&id, &["--commit", &sha]);
    // Amended, the first still on the branch through a merge: its number.
    git(&tree, &["commit", "-q", "--amend", "-m", &format!("One again\n\nChoix: {}#1", short(&id))]);
    let two = git(&tree, &["rev-parse", "HEAD"]);
    ok(&["report", &id, "--choix", "--question", "Other words", "--option", "o", "--pourquoi", "p", "--preuve", "e", "--commit", &two]);
    assert_eq!(noted(&id).iter().map(|c| (c.i("n"), c.t("commit"))).collect::<Vec<_>>(), vec![(1, two.clone())]);
    // The same words, another letter case and spacing, no commit: the same choice too.
    ok(&["report", &id, "--choix", "--question", "  OTHER   words ", "--option", "O", "--pourquoi", "p", "--preuve", "e"]);
    assert_eq!(noted(&id).len(), 1);
    assert!(noted(&id)[0].at("commit").is_null());
    // Other words without a commit: a new choice.
    ok(&["report", &id, "--choix", "--question", "Another question", "--option", "oui", "--pourquoi", "p", "--preuve", "e"]);
    assert_eq!(noted(&id).iter().map(|c| c.i("n")).collect::<Vec<_>>(), vec![1, 2]);
    in_pane(&w, "");
}
