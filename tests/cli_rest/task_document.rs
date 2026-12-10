//! A task's `--plan` document (docs/task-document.md): kept with its fingerprint, shown by `details`, read at the
//! verified head of the branch; and `--proposition`, with its build.
use crate::common;
use common::*;
use serde_json::{json, Value};
use sw::cli::{flags::{parse, refuse_unknown}, tasks::command};
use sw::json::*;
use sw::task_plan::{fingerprint, read as plan_text};

fn run(a: &[&str]) -> Result<Value, String> {
    let p = parse(&a.iter().map(|s| s.to_string()).collect::<Vec<_>>());
    refuse_unknown(a[0], &p).and_then(|_| command(a[0], &p)).map(|(v, _)| v).map_err(|e| e.msg)
}
fn add(w: &World, more: &[&str]) -> Result<String, String> { let root = w.root_str(); let mut a = vec!["add", "T", "--repo", root.as_str()]; a.extend(more); run(&a).map(|v| v.t("id")) }
fn details(id: &str) -> Value { run(&["details", id]).unwrap() }
fn commit(w: &World, file: &str, text: &str) { std::fs::write(w.root.join(file), text).unwrap(); git(&w.root, &["add", "-A"]); git(&w.root, &["commit", "-qm", file]); }
fn count() -> usize { sw::flow::live::board(true).len() }

#[test]
fn a_plan_that_is_there_is_kept_with_its_fingerprint_and_shown_and_one_that_is_not_adds_nothing() {
    let w = world();
    commit(&w, "plan.md", "Do this.\n\n");
    let out = w.base.join("prd.md");
    std::fs::write(&out, "The PRD.\n").unwrap();
    let (out, inner) = (out.display().to_string(), w.root.join("plan.md").display().to_string());
    for (given, path, in_repo, text) in [("plan.md", "plan.md", true, "Do this.\n\n"), ("./x/../plan.md", "plan.md", true, "Do this.\n\n"), (inner.as_str(), "plan.md", true, "Do this.\n\n"), (out.as_str(), out.as_str(), false, "The PRD.\n")] {
        let d = details(&add(&w, &["--plan", given]).unwrap());
        assert_eq!(d.at("taskPlan"), &json!({ "path": path, "inRepo": in_repo, "fingerprint": fingerprint(text), "says": format!("plan : {path}") }), "{given}");
    }
    let before = count();
    std::fs::write(w.root.join("draft.md"), "Not committed.\n").unwrap();
    let gone = w.base.join("gone.md").display().to_string();
    let odd = w.base.join("odd.md").display().to_string();
    std::fs::write(&odd, [0xff, 0xfe, 0x00]).unwrap();
    std::fs::write(w.root.join("odd.md"), [0xff, 0xfe, 0x00]).unwrap(); git(&w.root, &["add", "odd.md"]); git(&w.root, &["commit", "-qm", "odd"]);
    for (given, why) in [(odd.as_str(), "cannot be read"), ("odd.md", "is not text"), ("no.md", "no.md is not a file of the repo at HEAD"), ("draft.md", "is not a file of the repo"), (".", "names a file of the repo"), ("../prd.md", "names a file of the repo"), (gone.as_str(), "cannot be read")] {
        let e = add(&w, &["--plan", given]).unwrap_err();
        assert!(e.starts_with(&format!("--plan {given}: ")) && e.contains(why) && e.ends_with("Nothing was added."), "{e}");
    }
    assert!(add(&w, &["--plan"]).unwrap_err().contains("--plan needs a path"));
    assert!(add(&w, &["--plan="]).unwrap_err().contains("--plan needs a path"));
    assert!(add(&w, &["--no-plan"]).unwrap_err().contains("--plan needs a path"));
    assert_eq!(count(), before, "a refused plan adds nothing");
}

#[test]
fn a_proposition_is_kept_and_shown_and_a_task_after_it_is_its_build_also_once_started() {
    let w = world_with(Opts { repo: true, settings: json!({ "review.when": "never", "merge.by": "itself" }), ..Default::default() });
    w.script(json!({ "worker": [{ "files": { "a.txt": "1\n" }, "commit": "1", "note": "Did 1." }, { "files": { "b.txt": "2\n" }, "commit": "2", "note": "Did 2." }] }));
    commit(&w, ".risk-paths", "@proposition a.txt\n");
    let root = w.root_str();
    let first = run(&["add", "--proposition", "Propose", "--repo", &root]).unwrap().t("id");
    let build = add(&w, &["--after", &first, "--delegate"]).unwrap();
    let alone = add(&w, &[]).unwrap();
    let after_alone = add(&w, &["--after", &alone]).unwrap();
    let says = |id: &str| { let d = details(id); (d.b("proposition"), d.b("build")) };
    assert_eq!((says(&first), says(&build), says(&alone), says(&after_alone)), ((true, false), (false, true), (false, false), (false, false)));
    delegate(&first);
    assert_eq!(settle(&first).s("stage"), "done", "{}", task(&first).at("failure"));
    sw::housekeeping::housekeeping(&w.socket, sw::housekeeping::Force::Yes);
    let t = settle(&build);
    assert!(t.b("startedOnce") && t.s("stage") != "after", "{}", t.s("stage"));
    assert_eq!(says(&build), (false, true), "once its proposition is done it is still its build");
}

#[test]
fn a_task_without_a_plan_says_it_is_the_tasks_description_then_the_pull_requests() {
    let w = world();
    let id = add(&w, &[]).unwrap();
    assert_eq!(details(&id).at("taskPlan"), &json!({ "says": "plan : description de la tâche" }));
    sw::store::tasks::set(&id, json!({ "pr": "https://github.com/o/r/pull/7" })).unwrap();
    assert_eq!(details(&id).at("taskPlan"), &json!({ "says": "plan : description de la PR" }));
    assert_eq!(plan_text(&task(&id), "HEAD").unwrap(), None);
}

#[test]
fn a_plan_of_the_repo_is_read_at_the_verified_head_of_the_branch_never_in_the_main_checkout() {
    let w = world_with(Opts { repo: true, settings: json!({ "review.when": "never" }), ..Default::default() });
    let was = "\nDo this.\n\n";
    commit(&w, "plan.md", was);
    let now = format!("{was}Amendement A1\n\n");
    w.script(json!({ "worker": [{ "files": { "plan.md": now }, "commit": "v1", "note": "Did v1." }, { "files": { "f.txt": "v1\n" }, "commit": "v1", "note": "Did v1." }] }));
    let (id, same) = (add(&w, &["--plan", "plan.md"]).unwrap(), add(&w, &["--plan", "plan.md"]).unwrap());
    for i in [&id, &same] { delegate(i); assert_eq!(settle(i).s("stage"), "approval", "{}", task(i).at("failure")); }
    commit(&w, "plan.md", "Committed in the main copy.\n");
    std::fs::write(w.root.join("plan.md"), "Changed in the main copy.\n").unwrap();
    let text = |i: &str| { let t = task(i); plan_text(&t, t.s("reviewedHead")).unwrap().unwrap() };
    assert_eq!(text(&id), now);
    assert_eq!(text(&same), was);
    assert_eq!(fingerprint(&text(&same)), task(&same).at("taskPlan").s("fingerprint"), "an unchanged plan keeps its fingerprint");
    assert_ne!(fingerprint(&text(&id)), task(&id).at("taskPlan").s("fingerprint"));
}

#[test]
fn with_a_remote_a_plan_is_the_one_where_the_branch_starts_and_one_not_pushed_there_is_refused() {
    let w = world_with(Opts { repo: true, origin: true, ..Default::default() });
    commit(&w, "plan.md", "Pushed.\n");
    git(&w.root, &["push", "-q", "origin", "HEAD"]);
    commit(&w, "plan.md", "Not pushed.\n"); commit(&w, "mine.md", "Not pushed.\n");
    assert_eq!(details(&add(&w, &["--plan", "plan.md"]).unwrap()).at("taskPlan").s("fingerprint"), fingerprint("Pushed.\n"));
    let e = add(&w, &["--plan", "mine.md"]).unwrap_err();
    assert!(e.contains("mine.md is not a file of the repo at origin/"), "{e}");
}

#[test]
fn a_symbolic_link_is_no_plan_whether_its_target_is_there_or_not_and_an_absolute_path_through_one_is_its_target() {
    let w = world();
    commit(&w, "plan.md", "Do this.\n");
    for (link, to) in [("link.md", "plan.md"), ("broken.md", "gone.md")] { std::os::unix::fs::symlink(to, w.root.join(link)).unwrap(); git(&w.root, &["add", link]); }
    git(&w.root, &["commit", "-qm", "links"]);
    for link in ["link.md", "broken.md"] { let e = add(&w, &["--plan", link]).unwrap_err(); assert!(e.contains("is not a file of the repo"), "{e}"); }
    let d = details(&add(&w, &["--plan", &w.root.join("link.md").display().to_string()]).unwrap());
    assert_eq!((d.at("taskPlan").s("path"), d.at("taskPlan").s("fingerprint")), ("plan.md", fingerprint("Do this.\n").as_str()));
}

#[test]
fn a_plan_is_checked_before_its_task_exists_so_a_refused_one_takes_no_number() {
    let w = world();
    add(&w, &["--plan", "no.md"]).unwrap_err();
    assert!(!sw::store::files::data_dir().join("tasks/proj").exists(), "no task was ever there for another to wait for");
    assert_eq!(add(&w, &[]).unwrap(), "proj/1");
}

#[test]
fn a_plan_and_the_mark_go_to_another_machine_an_older_one_adds_nothing_and_a_task_after_one_there_is_its_build() {
    let w = world_with(Opts { repo: true, settings: json!({ "board.machines": "vm-b" }), ..Default::default() });
    let far = crate::far::Far::new(&w.base);
    commit(&w, "plan.md", "Do this.\n");
    far.answers("vm-b", "add-plan", &json!({ "ok": true, "id": "web/1", "msg": "web/1: added" }));
    run(&["add", "T", "--on", "vm-b", "--repo", "proj", "--plan", "plan.md", "--proposition"]).unwrap();
    let (_, what, req) = far.asked().pop().unwrap();
    assert_eq!((what.as_str(), req.s("plan"), req.b("proposition")), ("add-plan", "plan.md", true));
    // The same request at the door of that machine.
    let id = sw::remote::door("add-plan", &req).unwrap().t("id");
    let d = details(&id);
    assert_eq!((d.at("taskPlan").s("fingerprint"), d.b("proposition")), (fingerprint("Do this.\n").as_str(), true));
    let mut bad = req.clone(); bad["plan"] = json!("no.md");
    assert!(sw::remote::door("add-plan", &bad).err().unwrap().msg.contains("Nothing was added"));
    // Without either, the request every version answers.
    far.answers("vm-b", "add", &json!({ "ok": true, "id": "web/2", "msg": "" }));
    run(&["add", "T", "--on", "vm-b", "--repo", "proj"]).unwrap();
    assert_eq!(far.asked().pop().unwrap().1, "add");
    far.answers("vm-b", "add-plan", &json!({ "ok": false, "msg": "Unknown request \"add-plan\"." }));
    assert!(run(&["add", "T", "--on", "vm-b", "--proposition"]).unwrap_err().contains("older version"));
    // What that machine answers of its proposition, waited for here; then of its removal.
    let there = sw::after::far_ask::door(&json!({ "refs": [id] }));
    let mut a = there.at("tasks").get(0).unwrap().clone();
    assert!(a.b("proposition"));
    a["id"] = json!("web/1");
    far.answers("vm-b", "after", &json!({ "ok": true, "host": "vm-b", "tasks": [a] }));
    let build = add(&w, &["--after", "vm-b:web/1"]).unwrap();
    assert_eq!((details(&build).b("build"), details(&build).b("proposition")), (true, false));
    far.answers("vm-b", "after", &json!({ "ok": true, "host": "vm-b", "tasks": [{ "found": false, "msg": "No task" }] }));
    sw::after::far_ask::far_pass();
    assert!(details(&build).b("build"), "a proposition removed there had its build here");
}

#[test]
fn a_name_git_could_read_as_a_pattern_is_that_name_and_no_other() {
    let w = world();
    commit(&w, "plan.md", "Do this.\n"); commit(&w, "a[b]*.md", "Odd name.\n");
    let names = [":(literal)plan.md", ":(top)plan.md", ":/plan.md", "pla?.md", "*.md"];
    for n in names {
        let e = add(&w, &["--plan", n]).unwrap_err();
        assert!(e.contains("is not a file of the repo"), "{n}: {e}");
    }
    for n in [names[0], names[4]] { std::os::unix::fs::symlink("missing.md", w.root.join(n)).unwrap(); }
    git(&w.root, &["add", "-A"]); git(&w.root, &["commit", "-qm", "links"]);
    for n in [names[0], names[4]] { let e = add(&w, &["--plan", n]).unwrap_err(); assert!(e.contains("is not a file of the repo"), "{n}: {e}"); }
    assert_eq!(details(&add(&w, &["--plan", "a[b]*.md"]).unwrap()).at("taskPlan").s("fingerprint"), fingerprint("Odd name.\n"));
}

#[test]
fn a_tracked_file_named_by_its_absolute_path_in_any_checkout_of_the_repo_is_the_repos() {
    let w = world();
    commit(&w, "plan.md", "Do this.\n");
    let tree = w.base.join("linked");
    git(&w.root, &["worktree", "add", "-q", "-b", "side", &tree.display().to_string()]);
    for top in [&w.root, &tree] {
        std::fs::write(top.join("plan.md"), "A draft.\n").unwrap();
        let d = details(&add(&w, &["--plan", &top.join("plan.md").display().to_string()]).unwrap());
        assert_eq!(d.at("taskPlan"), &json!({ "path": "plan.md", "inRepo": true, "fingerprint": fingerprint("Do this.\n"), "says": "plan : plan.md" }));
        // Tracked there, not where the branch starts: refused as by its relative path, never read as a draft.
        std::fs::write(top.join("new.md"), "New.\n").unwrap(); git(top, &["add", "new.md"]);
        let e = add(&w, &["--plan", &top.join("new.md").display().to_string()]).unwrap_err();
        assert!(e.contains("new.md is not a file of the repo at HEAD"), "{e}");
        // Not tracked: a document of this machine.
        std::fs::write(top.join("prd.md"), "The PRD.\n").unwrap();
        assert!(!details(&add(&w, &["--plan", &top.join("prd.md").display().to_string()]).unwrap()).at("taskPlan").b("inRepo"));
    }
}

#[test]
fn two_worktrees_of_a_repo_whose_git_folder_is_elsewhere_are_the_same_repo() {
    let w = world();
    let at = |p: &str| w.base.join(p);
    let dir = |p: &str| at(p).display().to_string();
    git(&w.base, &["init", "-q", "-b", "main", "--separate-git-dir", &dir("store"), &dir("away")]);
    std::fs::write(at("away").join("plan.md"), "Do this.\n").unwrap();
    git(&at("away"), &["add", "-A"]); git(&at("away"), &["commit", "-qm", "init"]);
    for t in ["one", "two"] { git(&at("away"), &["worktree", "add", "-q", "-b", t, &dir(t)]); }
    for t in ["one", "two", "away"] {
        std::fs::write(at(t).join("plan.md"), "A draft.\n").unwrap();
        let id = run(&["add", "T", "--repo", &dir("one"), "--plan", &at(t).join("plan.md").display().to_string()]).unwrap().t("id");
        assert_eq!(details(&id).at("taskPlan"), &json!({ "path": "plan.md", "inRepo": true, "fingerprint": fingerprint("Do this.\n"), "says": "plan : plan.md" }), "{t}");
    }
    // Another repo's tracked file stays a document of this machine.
    let id = run(&["add", "T", "--repo", &w.root_str(), "--plan", &at("two").join("plan.md").display().to_string()]).unwrap().t("id");
    assert!(!details(&id).at("taskPlan").b("inRepo"));
}
