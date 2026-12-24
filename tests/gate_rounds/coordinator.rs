//! A coordinator starts a task stopped at the review limit again in your place, under `approve.coordinator yes`
//! (docs/who-speaks.md): its `retry`, `tell`, `review` and `fix` pass as yours, are kept on the task and told to
//! `board.notify`; under `no` they are refused, and a task's session stays refused under `yes`.
use super::limit::{limits, motif, tck_0001};
use super::total::{major, pass, settled, work};
use crate::common;
use common::pilot::{in_pane, ok};
use common::*;
use serde_json::json;
use sw::actions::finish_line as fl;
use sw::json::*;

fn as_coordinator<T>(f: impl FnOnce() -> T) -> T { let _co = sw::who_speaks::from_afar("coordinator"); f() }
thread_local! { static RAN: std::cell::RefCell<Vec<Vec<String>>> = const { std::cell::RefCell::new(vec![]) }; }
/// The jobs run, `board.notify`'s commands kept (their environment) and not run.
fn notified() -> Vec<Vec<String>> {
    flush();
    sw::runner::drain_jobs(&|job, id, extra| { if job == "notify" { RAN.with(|r| r.borrow_mut().push(extra.to_vec())); } else { sw::jobs::run_job(job, id, extra); } flush(); });
    RAN.with(|r| r.borrow().clone())
}
/// Every way to start it again, as a coordinator: each refused, nothing changed.
fn all_refused(id: &str, want: &str) {
    let before = task(id);
    let said = as_coordinator(|| [fl::retry(id), fl::send_error(id), fl::send_review(id), fl::send_failure(id), sw::actions::talk::tell(id, "Go on.", false)]);
    for s in said { let e = s.err().expect("refused").msg; assert!(e.contains(want), "{e}"); }
    assert_eq!(task(id), before);
}

#[test]
fn under_no_a_coordinators_retry_tell_review_and_fix_at_the_limit_are_refused() {
    let w = limits(false);
    let id = tck_0001(&w);
    assert_eq!(motif(&id), "limite-revue");
    all_refused(&id, "only the human starts it again");
}

#[test]
fn under_yes_a_session_stays_refused_and_a_coordinators_retry_starts_it_again_kept_and_told() {
    let w = limits(false);
    let id = tck_0001(&w);
    ok(&["set", "approve.coordinator", "yes"]);
    ok(&["set", "board.notify", "notify-me"]);
    notified();
    let before = task(&id);
    unsafe { std::env::set_var("CLAUDECODE", "1") }
    for said in [fl::retry(&id), fl::send_review(&id), fl::send_failure(&id), sw::actions::talk::tell(&id, "Go on.", false)] { assert!(said.err().unwrap().msg.contains("coordinator --project proj tell")); }
    unsafe { std::env::remove_var("CLAUDECODE") }
    for by in ["session", ""] { let _as = sw::who_speaks::from_afar(by); assert!(fl::retry(&id).is_err()); }
    // said to be a coordinator, but from the task's own pane: a session still
    in_pane(&w, before.at("link").s("pane"));
    all_refused(&id, "coordinator --project proj tell");
    in_pane(&w, "");
    assert_eq!(task(&id), before);
    w.script(json!({ "worker": (20..29).map(|n| work(n, true)).collect::<Vec<_>>(), "reviewer": [major("Again"), pass()] }));
    as_coordinator(|| fl::retry(&id)).unwrap();
    let t = task(&id);
    assert_eq!((t.s("stage"), motif(&id).as_str(), t.i("reviewRounds"), sw::finish::rounds::spent(&t)), ("working", "", 0, 0));
    let kept = t.arr("coordinatorApprovals").to_vec();
    assert_eq!((kept.len(), kept[0].s("what"), kept[0].s("by")), (1, "relance", "coordinator"), "{kept:?}");
    assert!(kept[0].i("at") > 0 && kept[0].b("risk"), "{kept:?}");
    let ran = notified();
    let env = ran.iter().find(|e| e.iter().any(|x| x == "HERDR_PROJECTS_EVENT=approuvé par un coordinateur")).unwrap_or_else(|| panic!("{ran:?}"));
    assert!(env.iter().any(|x| x == &format!("HERDR_PROJECTS_ID={id}")) && env.iter().any(|x| x.starts_with("HERDR_PROJECTS_TITLE=") && x.contains("relancé à la limite de revue par coordinator")), "{env:?}");
    let t = settled(&id, "approval");
    assert_eq!((t.s("stage"), motif(&id).as_str(), sw::finish::rounds::spent(&t)), ("approval", "", 1), "one round of its own again: {}", t.at("failure"));
}

#[test]
fn under_yes_a_coordinators_tell_at_the_limit_starts_it_again_with_its_counts_at_0() {
    let w = limits(false);
    let id = tck_0001(&w);
    ok(&["set", "approve.coordinator", "yes"]);
    as_coordinator(|| sw::actions::talk::tell(&id, "Go on.", false)).unwrap();
    let t = task(&id);
    assert_eq!((t.s("stage"), motif(&id).as_str(), t.i("reviewRounds"), t.i("checkFails")), ("working", "", 0, 0));
    assert_eq!(t.arr("coordinatorApprovals").iter().map(|k| k.t("what")).collect::<Vec<_>>(), vec!["relance".to_string()]);
}

#[test]
fn in_an_autopilot_turn_a_coordinators_retry_and_tell_at_the_limit_pass_only_under_yes() {
    use common::pilot::*;
    let w = pilot_world();
    let co = proj(&w);
    w.script(json!({ "coordinator": [{ "status": "working" }, { "status": "working" }], "worker": [{ "status": "working" }] }));
    ok(&["autopilot", "on", "--project", "proj", "--goal", "Docs", "--autopilot.every", "none", "--autopilot.startAtOnce", "no"]);
    tick(&w);
    in_pane(&w, &pane_of(&co));
    ok(&["add", "Mine", "--repo", "proj"]);
    let id = sw::store::tasks::list(Default::default()).into_iter().find(|t| t.s("title") == "Mine").unwrap().t("id");
    ok(&["delegate", &id]);
    settle(&id);
    assert!(sw::autopilot::turn::autopilot_turn(&co));
    sw::store::tasks::reopen(&id, |t| { t.put("stage", "failed"); t.put("blocked", json!({ "motif": "limite-revue", "msg": "7" })); Ok(sw::store::tasks::Change::Write) }).unwrap();
    let guard = |cmd: &str| sw::autopilot::allow::guard(cmd, &[cmd.to_string(), id.clone()], &Obj::new(), None);
    for cmd in ["retry", "tell", "delegate"] { assert!(guard(cmd).err().unwrap().msg.contains("review limit"), "{cmd} under no"); }
    in_pane(&w, "");
    ok(&["set", "approve.coordinator", "yes"]);
    in_pane(&w, &pane_of(&co));
    for cmd in ["retry", "tell"] { assert!(guard(cmd).unwrap().is_some(), "{cmd} under yes"); }
    assert!(guard("delegate").is_err(), "a delegate of it is still the human's");
    in_pane(&w, "");
}
