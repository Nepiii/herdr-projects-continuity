//! What the job of the check on main makes of what it is handed: a value missing or not readable runs the check, one that
//! came through a file an agent can write is not taken, and a skipped check lets the after-merge step run.
use super::*;

/// A merge whose own values are right: the task, and the job's arguments with the proof after them.
fn made(w: &World, how: &str) -> (String, Vec<String>) {
    set_value("merge.method", &json!(how), &Scope::you()).unwrap();
    let id = to_approval(w, "Work");
    let mut args = merge_keeping(&id)[0].1.clone();
    assert_eq!(args.len(), 4, "another runner's merge hands on no proof");
    let tree = git(&w.root, &["rev-parse", &format!("{}^{{tree}}", args[0])]);
    args.extend([tree, args[2].clone(), GREEN.to_string()]);
    (id, args)
}

#[test]
fn a_value_missing_or_not_readable_runs_the_check() {
    for how in HOWS {
        let w = world_of(json!({ "check.command": GREEN }), false);
        let (id, good) = made(&w, how);
        let ran = checks(&w);
        let mut bad: Vec<Vec<String>> = (4..7).flat_map(|n| ["", "not one"].map(|v| { let mut b = good.clone(); b[n] = v.into(); b })).collect();
        bad.extend([4, 5, 6].map(|n| good[..n].to_vec()));
        for (i, b) in bad.iter().enumerate() {
            main_check_job(&id, b);
            assert_eq!(checks(&w), ran + i + 1, "{how}: {b:?}");
            assert!(!skipped(&task(&id)));
        }
        // GitHub did not say the commit: told as not checked, as ever.
        let mut unknown = good.clone(); unknown[0] = String::new();
        assert!(title(&run_all(&id, &unknown)[0]).starts_with("main non contrôlé"));
        main_check_job(&id, &good);
        assert_eq!(checks(&w), ran + bad.len(), "{how}: all of them right, it is skipped");
        assert!(skipped(&task(&id)), "{how}");
    }
}

#[test]
fn a_check_proves_nothing_where_main_was_not_taken_in_or_the_files_are_not_the_commit_s() {
    use sw::{land::same_content::passed, sync::Synced};
    let w = world_of(json!({}), false);
    let head = git(&w.root, &["rev-parse", "HEAD"]);
    let on = |status: &'static str, target: &str| Synced { status, target: target.into(), ..Default::default() };
    let proof = passed(&w.root, &head, GREEN, Some(&on("current", &head))).unwrap();
    assert_eq!((proof.main.as_str(), proof.tree), (head.as_str(), git(&w.root, &["rev-parse", "HEAD^{tree}"])));
    for r in [None, Some(on("error", "")), Some(on("skip", &head)), Some(on("current", ""))] { assert_eq!(passed(&w.root, &head, GREEN, r.as_ref()), None); }
    let r = on("merged", &head);
    for before in ["", "another"] { assert_eq!(passed(&w.root, before, GREEN, Some(&r)), None, "the commit it began on"); }
    std::fs::write(w.root.join("left.txt"), "x\n").unwrap();
    assert_eq!(passed(&w.root, &head, GREEN, Some(&r)), None, "a file git does not have");
}

#[test]
fn a_clean_up_put_off_and_tried_again_keeps_the_words_of_the_skipped_check_on_the_task_s_line() {
    let w = world_of(json!({ "check.command": GREEN }), false);
    let id = to_approval(&w, "Work");
    let at = |s: String| { sw::store::tasks::patch(&id, |t| t.obj_mut("link").put("socket", s.clone())).unwrap(); };
    at(w.base.join("gone.sock").display().to_string()); // its herdr session is down: nothing is cleaned up yet
    let mut args = merge_keeping(&id)[0].1.clone();
    args.extend([git(&w.root, &["rev-parse", &format!("{}^{{tree}}", args[0])]), args[2].clone(), GREEN.to_string()]);
    assert!(task(&id).at("tidy").b("msg"), "put off: {}", task(&id).s("msg"));
    main_check_job(&id, &args);
    assert!(skipped(&task(&id)));
    sw::land::cleanup_job(&id, "always");
    let t = task(&id);
    assert!(skipped(&t) && t.s("msg").contains("Kept: "), "put off again: {}", t.s("msg"));
    at(w.socket.clone());
    sw::land::cleanup_job(&id, "always");
    let t = task(&id);
    assert!(t.b("cleaned") && skipped(&t), "{}", t.s("msg"));
    assert_eq!(t.s("msg").matches("check on main skipped").count(), 1, "{}", t.s("msg"));
}

#[test]
fn what_a_check_proved_is_never_taken_from_a_file_an_agent_can_write() {
    let w = world_of(json!({ "check.command": GREEN }), false);
    let (id, good) = made(&w, "squash");
    sw::runner::outside::ask("maincheck", &id, &good.iter().map(String::as_str).collect::<Vec<_>>());
    sw::runner::outside::start_asked();
    assert_eq!(asked(), vec![(id, good[..4].to_vec())]);
}

#[test]
fn a_skipped_check_counts_as_passed_for_the_after_merge_step_and_a_red_main_is_still_told_when_it_runs() {
    for how in HOWS {
        // The step does not run on a red main; the check fails on main alone, so skipping is what lets it run.
        let step = json!({ "commands": ["echo step >> \"$HERDR_PROJECTS_REPO/../step.log\""], "mainRed": "stop" });
        for by in ["itself", "you"] {
            let w = world_with(Opts { repo: true, settings: json!({ "review.when": "never", "board.notify": "tell-me", "check.command": RED_ON_MAIN, "merge.method": how, "merge.by": by }), repo_settings: Some(json!({ "merge.then": step })), ..Default::default() });
            w.script(json!({ "worker": [{ "files": { "f.txt": "v1\n" }, "commit": "v1", "note": "Did v1." }] }));
            let id = w.add("Work");
            delegate(&id);
            settle(&id);
            if by == "you" { finish_line::approve(&id, None, false).unwrap(); }
            let red = std::cell::Cell::new(0);
            for _ in 0..6 { sw::runner::drain_jobs(&|job, id, extra| if job == "notify" { if extra.iter().any(|x| x == "HERDR_PROJECTS_EVENT=main rouge") { red.set(red.get() + 1); } } else { sw::jobs::run_job(job, id, extra); flush(); }); }
            let t = task(&id);
            if by == "itself" {
                assert_eq!((t.s("stage"), red.get()), ("done", 0), "{how}: {}", t.at("failure"));
                assert_eq!(t.at("mergeThen").s("main"), "green");
                assert!(skipped(&t), "{how}: said on its last line too: {}", t.s("msg"));
                assert_eq!(read(&w.base.join("step.log")), "step\n");
            } else {
                assert_eq!((t.s("stage"), t.at("mainCheck").s("result"), red.get()), ("failed", "red", 1), "{how}");
                assert!(!w.base.join("step.log").exists());
            }
        }
    }
}
