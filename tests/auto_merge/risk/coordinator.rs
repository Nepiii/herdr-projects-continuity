//! A coordinator says your yes under `approve.coordinator yes` (docs/who-speaks.md): `approve` of a risky task and
//! `approve --anyway` pass, are kept on the task and told to `board.notify`; a task's session stays refused, and only
//! you change the setting.
use super::*;
use common::pilot::{cli, in_pane};

/// A risky task, reviewed and held by a conform QA, waiting at approval; `board.notify` runs a command.
fn reviewed(coordinator_yes: bool) -> (World, String) {
    let w = kept(json!({ "merge.by": "you", "review.when": "repos", "board.notify": "notify-me" }));
    if coordinator_yes { cli(&["set", "approve.coordinator", "yes"]).unwrap(); }
    declare(&w, Some("acme-gateway/\n"));
    let pass = json!({ "verdict": { "meets": true, "text": "Looked at it.", "findings": [] } });
    w.script(json!({ "worker": [change("acme-gateway/app.mjs")], "reviewer": [pass], "qa": [{ "qa": {} }] }));
    let id = add(&w, "", &[]);
    delegate(&id);
    let t = settle(&id);
    assert_eq!((t.s("stage"), t.at("risk").s("class")), ("approval", "risqué"), "{}", json!(t));
    (w, id)
}
fn as_coordinator<T>(f: impl FnOnce() -> T) -> T { let _co = sw::who_speaks::from_afar("coordinator"); f() }
fn as_session<T>(f: impl FnOnce() -> T) -> T { sw::who_speaks::set_terminal(Some(false)); let out = f(); sw::who_speaks::set_terminal(Some(true)); out }
thread_local! { static RAN: std::cell::RefCell<Vec<Vec<String>>> = const { std::cell::RefCell::new(vec![]) }; }
/// The jobs run, `board.notify`'s commands kept (their environment) and not run.
fn notified() -> Vec<Vec<String>> {
    flush();
    sw::runner::drain_jobs(&|job, id, extra| { if job == "notify" { RAN.with(|r| r.borrow_mut().push(extra.to_vec())); } else { sw::jobs::run_job(job, id, extra); } flush(); });
    RAN.with(|r| r.borrow().clone())
}
/// Its last review failed, as the gate tags it.
fn failed_review(id: &str) {
    sw::store::tasks::reopen(id, |t| { let mut rv = t.at("review").clone(); rv["pass"] = json!(false); t.put("review", rv); Ok(sw::store::tasks::Change::Write) }).unwrap();
    assert!(sw::status_words::review_failed(&task(id)), "{}", task(id).at("review"));
}
fn told(env: &[String], what: &str) -> bool { env.iter().any(|e| e == what) }

#[test]
fn under_no_a_coordinators_approve_of_a_risky_task_and_its_anyway_are_refused() {
    let (w, id) = reviewed(false);
    let e = as_coordinator(|| approve(&id, None, false)).err().expect("refused under no").msg;
    assert!(e.contains("risky") && e.contains("Jean's approval"), "{e}");
    let e = as_coordinator(|| approve(&id, None, true)).err().expect("--anyway refused under no").msg;
    assert!(e.contains("Jean's own"), "{e}");
    failed_review(&id);
    sw::store::tasks::reopen(&id, |t| { t.put("risk", json!({ "class": "ordinaire" })); Ok(sw::store::tasks::Change::Write) }).unwrap();
    let e = as_coordinator(|| approve(&id, None, true)).err().expect("--anyway over a failed review refused under no").msg;
    assert!(e.contains("--anyway") && e.contains("Jean's own"), "{e}");
    assert_eq!(settle(&id).s("stage"), "approval");
    assert!(!gh_log(&w).contains("pr merge"), "{}", gh_log(&w));
}
#[test]
fn under_yes_a_session_stays_refused_and_a_coordinators_yes_merges_a_risky_task_kept_and_told() {
    let (w, id) = reviewed(true);
    let e = as_session(|| approve(&id, None, false)).err().expect("a session is refused under yes").msg;
    assert!(e.contains("coordinator --project proj tell"), "{e}");
    assert!(as_session(|| approve(&id, None, true)).is_err(), "a session's --anyway too");
    // Said to be a coordinator, but from a task's own pane (a session whose folder is a coordinator's): a session still.
    let pane = task(&id).at("link").t("pane");
    assert!(!pane.is_empty());
    in_pane(&w, &pane);
    let e = as_coordinator(|| approve(&id, None, false)).err().expect("a task's pane is refused under yes").msg;
    in_pane(&w, "");
    assert!(e.contains("coordinator --project proj tell"), "{e}");
    as_coordinator(|| approve(&id, None, false)).unwrap();
    let kept = task(&id).arr("coordinatorApprovals").to_vec();
    assert_eq!(kept.len(), 1, "{kept:?}");
    assert_eq!((kept[0].s("by"), kept[0].at("anyway"), kept[0].s("risk")), ("coordinator", &json!(false), "risqué"), "{kept:?}");
    assert!(kept[0].i("at") > 0);
    let ran = notified();
    let env = ran.iter().find(|e| told(e, "HERDR_PROJECTS_EVENT=approuvé par un coordinateur")).unwrap_or_else(|| panic!("{ran:?}"));
    assert!(told(env, &format!("HERDR_PROJECTS_ID={id}")) && env.iter().any(|e| e.starts_with("HERDR_PROJECTS_TITLE=") && e.contains("classe risqué")), "{env:?}");
    assert_eq!(settle(&id).s("stage"), "done");
    assert!(gh_log(&w).contains("pr merge"), "{}", gh_log(&w));
}
#[test]
fn under_yes_a_coordinators_anyway_passes_over_a_failed_review_and_says_so() {
    let (_w, id) = reviewed(true);
    failed_review(&id);
    let e = as_coordinator(|| approve(&id, None, false)).err().expect("without --anyway, a failed review: refused").msg;
    assert!(e.contains("last review failed"), "{e}");
    as_coordinator(|| approve(&id, None, true)).unwrap();
    let kept = task(&id).arr("coordinatorApprovals").to_vec();
    assert_eq!((kept.len(), kept[0].at("anyway")), (1, &json!(true)), "{kept:?}");
    assert!(notified().iter().any(|e| e.iter().any(|x| x.starts_with("HERDR_PROJECTS_TITLE=") && x.contains("(--anyway)"))));
    assert_eq!(settle(&id).s("stage"), "done");
}
#[test]
fn only_you_change_approve_coordinator() {
    let _w = kept(json!({}));
    for args in [["set", "approve.coordinator", "yes"].as_slice(), ["unset", "approve.coordinator"].as_slice()] {
        let e = as_coordinator(|| cli(args)).err().expect("a coordinator's is refused").msg;
        assert!(e.contains("approve.coordinator") && e.contains("only the human"), "{e}");
        let e = as_session(|| cli(args)).err().expect("a session's is refused").msg;
        assert!(e.contains("only the human"), "{e}");
        assert_eq!(sw::store::settings::lookup::setting_text("approve.coordinator", None), "no");
    }
    cli(&["set", "approve.coordinator", "yes"]).unwrap();
    assert_eq!(sw::store::settings::lookup::setting_text("approve.coordinator", None), "yes");
    assert!(as_coordinator(|| cli(&["unset", "approve.coordinator"])).is_err());
    assert_eq!(sw::store::settings::lookup::setting_text("approve.coordinator", None), "yes");
}
