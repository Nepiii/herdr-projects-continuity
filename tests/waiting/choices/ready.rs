//! What `ready` asks of a choice's commit: there, one per choice and one choice in it, the change that was reported; a
//! refused `ready` leaves none standing; `git revert` undoes a choice whole.
use super::*;

#[test]
fn ready_is_refused_without_a_choices_commit_or_with_two_choices_in_one_and_taken_once_in_order() {
    let w = world();
    let (id, tree) = as_agent(&w);
    // Its commit lacks the line.
    let bare = commit(&tree, "a.md", "Choice one, unnamed");
    note(&id, &["--commit", &bare]);
    let why = ready_refused(&id);
    assert!(why.contains(&format!("Choix: {id}#1")), "{why}");
    // Not a line at the end of the message.
    git(&tree, &["commit", "-q", "--amend", "-m", &format!("One\n\nChoix: {id}#1\n\nAnd more words.")]);
    ready_refused(&id);
    // The refusal says where the line goes, in both its forms.
    let why = ready_refused(&id);
    assert!(why.contains("in its last paragraph") && why.contains(&format!("Choix: {}#1", short(&id))), "{why}");
    // Another task's, another number's: not its own.
    git(&tree, &["commit", "-q", "--amend", "-m", "One\n\nChoix: proj/99#1"]);
    ready_refused(&id);
    git(&tree, &["commit", "-q", "--amend", "-m", &format!("One\n\nChoix: {id}#11")]);
    ready_refused(&id);
    // Two lines at the end: refused, also when both choices are reported with it.
    git(&tree, &["commit", "-q", "--amend", "-m", &format!("One\n\nChoix: {id}#1\nChoix: {id}#2")]);
    assert!(ready_refused(&id).contains("two"), "two lines");
    note(&id, &["--commit", "HEAD"]);
    ready_refused(&id);
    // Each in a commit of its own, beside the lines an agent's program adds: taken, once reported so.
    git(&tree, &["commit", "-q", "--amend", "-m", &format!("One\n\nChoix: {id}#1\nCo-Authored-By: Claude <noreply@anthropic.com>\nClaude-Session: https://claude.ai/x")]);
    let one = git(&tree, &["rev-parse", "HEAD"]);
    ready_refused(&id); // rewritten since it was reported
    note(&id, &["--commit", &one]);
    let why = ready_refused(&id);
    assert!(why.contains("#2"), "{why}");
    let two = commit(&tree, "b.md", &format!("Two\n\nChoix: {}#2", short(&id)));
    ready_refused(&id); // another change than the one reported as 2
    note(&id, &["--commit", &two]);
    commit(&tree, "c.md", "The rest of the work");
    ready_passes(&id);
    assert_eq!(noted(&id).iter().map(|c| c.t("commit")).collect::<Vec<_>>(), vec![one, two]);
    in_pane(&w, "");
}

#[test]
fn ready_is_refused_when_the_commit_left_the_branch_and_another_tasks_squashed_lines_on_main_count_for_nothing() {
    let w = world();
    let (id, tree) = as_agent(&w);
    let sha = commit(&tree, "a.md", &format!("One\n\nChoix: {id}#1"));
    note(&id, &["--commit", &sha]);
    git(&tree, &["reset", "-q", "--hard", "HEAD~1"]);
    ready_refused(&id);
    git(&tree, &["reset", "-q", "--hard", &sha]);
    // Main moved on with another task's work, squashed: both its choices in one message.
    commit(&w.root, "other.md", "Other work (#3)\n\nChoix: proj/77#1\nChoix: proj/77#2");
    git(&tree, &["merge", "-q", "-m", "main in", "main"]);
    ready_passes(&id);
    in_pane(&w, "");
}

#[test]
fn another_commit_with_the_choices_line_is_not_its_commit_until_it_is_reported_so() {
    let w = world();
    let (id, tree) = as_agent(&w);
    let line = format!("One\n\nChoix: {id}#1");
    let sha = commit(&tree, "ex4.txt", &line);
    note(&id, &["--commit", &sha]);
    git(&tree, &["reset", "-q", "--hard", "HEAD~1"]);
    commit(&tree, "independent.txt", &line);
    let why = ready_refused(&id);
    assert!(why.contains("--choix") && why.contains("#1"), "{why}");
    assert_eq!(noted(&id)[0].s("commit"), sha);
    // Said to be its commit now: the same choice, not a second one.
    note(&id, &["--commit", "HEAD"]);
    assert_eq!(noted(&id).len(), 1);
    ready_passes(&id);
    // Rebased: said again, for no comparison of two commits says which one undoes the choice.
    git(&tree, &["reset", "-q", "--hard", "HEAD~1"]);
    commit(&tree, "before.txt", "Before");
    git(&tree, &["cherry-pick", noted(&id)[0].s("commit")]);
    refused(&["report", &id, "--state", "ready", "--msg", "Done."]);
    note(&id, &["--commit", "HEAD"]);
    ready_passes(&id);
    assert_eq!(noted(&id)[0].s("commit"), git(&tree, &["rev-parse", "HEAD"]));
    // Still on the branch: reported again, it is the same choice still.
    note(&id, &["--commit", "HEAD"]);
    assert_eq!(noted(&id).len(), 1);
    in_pane(&w, "");
}

#[test]
fn the_same_lines_changed_elsewhere_in_the_file_or_spaced_otherwise_are_not_the_commit_reported() {
    let w = world();
    let (id, tree) = as_agent(&w);
    let section = |name: &str, v: &str| format!("[{name}]\n\n\n\nstatus = {v}\n\n\n\n");
    let put = |text: String, line: &str| { std::fs::write(tree.join("conf.ini"), text).unwrap(); git(&tree, &["add", "-A"]); git(&tree, &["commit", "-qm", line]); git(&tree, &["rev-parse", "HEAD"]) };
    put(section("staging", "off") + &section("production", "off"), "Base");
    let line = format!("One\n\nChoix: {id}#1");
    let sha = put(section("staging", "on") + &section("production", "off"), &line);
    note(&id, &["--commit", &sha]);
    for other in [section("staging", "off") + &section("production", "on"), section("staging", "o n") + &section("production", "off")] {
        git(&tree, &["reset", "-q", "--hard", "HEAD~1"]);
        put(other, &line);
        ready_refused(&id);
        assert_eq!(noted(&id)[0].s("commit"), sha);
    }
    in_pane(&w, "");
}

#[test]
fn an_empty_commit_is_no_choices_commit_reported_or_put_in_a_merges_place() {
    let w = world();
    let (id, tree) = as_agent(&w);
    let line = format!("One\n\nChoix: {id}#1");
    git(&tree, &["checkout", "-q", "-b", "aside"]);
    commit(&tree, "choice.txt", "Choice");
    git(&tree, &["checkout", "-q", "-"]);
    git(&tree, &["merge", "-q", "--no-ff", "aside", "-m", &line]);
    note(&id, &["--commit", "HEAD"]);
    git(&tree, &["reset", "-q", "--hard", "HEAD~1"]);
    commit(&tree, "choice.txt", "Unmarked");
    git(&tree, &["commit", "-q", "--allow-empty", "-m", &line]);
    ready_refused(&id);
    note(&id, &["--commit", "HEAD"]);
    assert!(ready_refused(&id).contains("changes no file"));
    in_pane(&w, "");
}

#[test]
fn a_merge_that_carries_a_choice_is_refused() {
    let w = world();
    let (id, tree) = as_agent(&w);
    git(&tree, &["checkout", "-q", "-b", "aside"]);
    commit(&tree, "choice.txt", "Choice");
    commit(&tree, "unrelated.txt", "Unrelated");
    git(&tree, &["checkout", "-q", "-"]);
    git(&tree, &["merge", "-q", "--no-ff", "aside", "-m", &format!("In\n\nChoix: {id}#1")]);
    note(&id, &["--commit", "HEAD"]);
    assert!(ready_refused(&id).contains("merge"));
    in_pane(&w, "");
}

#[test]
fn a_finish_that_has_taken_a_ready_stops_when_the_next_is_refused_or_a_commit_is_noted() {
    let w = world();
    let (id, tree) = as_agent(&w);
    let sha = commit(&tree, "ex4.txt", &format!("One\n\nChoix: {id}#1"));
    note(&id, &["--commit", &sha]);
    for noting in [false, true] {
        for taken in [false, true] {
            ready_passes(&id);
            let t = sw::runner::claim(&id, "finish", |t| if taken { let n = t.at("ready").at("n").clone(); t.obj_mut("handled").put("ready", n); }).unwrap().unwrap();
            let mut g = sw::runner::Guard::new(&id);
            g.expect(&t, &[]);
            assert!(g.check().is_ok());
            if noting { note(&id, &["--commit", &sha]); } else { git(&tree, &["reset", "-q", "--hard", "HEAD~1"]); refused(&["report", &id, "--state", "ready", "--msg", "Done."]); }
            assert!(g.check().is_err() && g.set(|t| t.put("stage", "done")).is_err(), "{noting} {taken}");
            assert_eq!((task(&id).s("stage"), sw::flow::ready::pending(&task(&id))), ("working", false));
            sw::runner::release(&id, false);
            // The choices as they were, for the next.
            git(&tree, &["reset", "-q", "--hard", &sha]);
            sw::store::tasks::patch(&id, |t| { let first = t.arr("choix")[0].clone(); t.put("choix", json!([first])); t.put("choixBranch", json!([1])); t.put("runner", Value::Null); }).unwrap();
        }
    }
    in_pane(&w, "");
}

#[test]
fn a_ready_refused_for_a_committed_report_stops_a_finish_under_way_too() {
    let w = world();
    let (id, tree) = as_agent(&w);
    in_pane(&w, "");
    ok(&["set", "repo.documents", "docs", "--repo", "proj"]);
    in_pane(&w, &task(&id).at("link").t("pane"));
    let sha = commit(&tree, "ex4.txt", &format!("One\n\nChoix: {id}#1"));
    note(&id, &["--commit", &sha]);
    ready_passes(&id);
    let t = sw::runner::claim(&id, "finish", |t| { let n = t.at("ready").at("n").clone(); t.obj_mut("handled").put("ready", n); }).unwrap().unwrap();
    let mut g = sw::runner::Guard::new(&id);
    g.expect(&t, &[]);
    git(&tree, &["reset", "-q", "--hard", "HEAD~1"]);
    commit(&tree, "rapport.md", "A report");
    let why = refused(&["report", &id, "--state", "ready", "--msg", "Done."]);
    assert!(why.contains("rapport.md"), "{why}");
    assert!(g.check().is_err() && g.set(|t| t.put("stage", "done")).is_err());
    assert_eq!((task(&id).s("stage"), sw::flow::ready::pending(&task(&id))), ("working", false));
    in_pane(&w, "");
}

#[test]
fn a_choice_over_two_commits_is_refused_until_it_is_in_one() {
    let w = world();
    let (id, tree) = as_agent(&w);
    let one = commit(&tree, "ex4.txt", &format!("One\n\nChoix: {id}#1"));
    note(&id, &["--commit", &one]);
    commit(&tree, "more-ex4.txt", &format!("More\n\nChoix: {id}#1"));
    assert!(ready_refused(&id).contains("2 commits"));
    git(&tree, &["reset", "-q", "--soft", "HEAD~2"]);
    git(&tree, &["commit", "-qm", &format!("One\n\nChoix: {id}#1")]);
    ready_refused(&id); // another change than the one reported
    note(&id, &["--commit", "HEAD"]);
    ready_passes(&id);
    git(&tree, &["revert", "--no-edit", noted(&id)[0].s("commit")]);
    assert!(!tree.join("ex4.txt").exists() && !tree.join("more-ex4.txt").exists());
    in_pane(&w, "");
}

#[test]
fn a_refused_ready_takes_back_the_one_before_it_pending_or_under_way() {
    let w = world();
    let (id, tree) = as_agent(&w);
    let sha = commit(&tree, "ex4.txt", &format!("One\n\nChoix: {id}#1"));
    note(&id, &["--commit", &sha]);
    ready_passes(&id);
    git(&tree, &["reset", "-q", "--hard", "HEAD~1"]);
    refused(&["report", &id, "--state", "ready", "--msg", "Done."]);
    assert!(!sw::flow::ready::pending(&task(&id)));
    let p = task(&id).at("link").t("pane");
    w.patch(|s| { for x in s["panes"].as_array_mut().unwrap() { if x.s("pane_id") == p { x["agent"]["status"] = json!("idle"); } } });
    sw::jobs::run_job("finish", &id, &[]);
    assert_eq!(task(&id).s("stage"), "working", "{}", task(&id).s("msg"));
    // Taken already: its finish line stops (runner.rs, by the number of its agent's reports), and it works again.
    for stage in ["checking", "approval"] {
        sw::store::tasks::patch(&id, |t| { t.put("stage", stage); }).unwrap();
        let n = task(&id).i("reportSeq");
        refused(&["report", &id, "--state", "ready", "--msg", "Done."]);
        assert_eq!((task(&id).s("stage"), task(&id).i("reportSeq")), ("working", n + 1), "{stage}");
    }
    // One that waits for you goes on waiting.
    ok(&["report", &id, "--state", "blocked", "--motif", "client", "--msg", "why", "--question", "May I continue?", "--suggest", "Yes, continue.", "--pourquoi", "The work is ready for a decision."]);
    ready_refused(&id);
    in_pane(&w, "");
}

#[test]
fn a_choice_noted_after_ready_takes_that_ready_back_so_its_commit_is_looked_at_too() {
    let w = world();
    let (id, tree) = as_agent(&w);
    ready_passes(&id);
    note(&id, &[]);
    assert!(sw::flow::ready::pending(&task(&id)), "without a commit there is nothing to look at");
    commit(&tree, "a.md", "No line");
    let said = note(&id, &["--commit", "HEAD"]);
    assert!(said.contains("ready") && !sw::flow::ready::pending(&task(&id)), "{said}");
    ready_refused(&id);
    in_pane(&w, "");
}

#[test]
fn git_revert_of_a_choices_commit_undoes_that_choice_alone() {
    let w = world();
    let (id, tree) = as_agent(&w);
    let one = commit(&tree, "one.md", &format!("One\n\nChoix: {id}#1"));
    let two = commit(&tree, "two.md", &format!("Two\n\nChoix: {id}#2"));
    commit(&tree, "rest.md", "The rest");
    note(&id, &["--commit", &one]);
    note(&id, &["--commit", &two]);
    ready_passes(&id);
    let c = noted(&id)[0].t("commit");
    git(&tree, &["revert", "--no-edit", &c]);
    assert!(!tree.join("one.md").exists() && tree.join("two.md").exists() && tree.join("rest.md").exists());
    assert_eq!(git(&tree, &["diff", "--name-only", "HEAD~1", "HEAD"]), "one.md");
    // Undone that way, its commit is still on the branch.
    ready_passes(&id);
    in_pane(&w, "");
}
