//! A working report's ETA is a one-shot wake, even with the terminal board closed.
use super::{at_work, pane, reported, says};
use crate::common::{self, *};
use common::pilot::{in_pane, ok, refused};
use serde_json::json;
use std::rc::Rc;
use sw::herdr::cli::{Fake, Ran};
use sw::json::*;

#[test]
fn a_result_is_waited_for_by_the_agent_and_the_keeper_wakes_it_at_its_reported_eta() {
    let w = world();
    let (id, file) = at_work(&w, false, 2);
    in_pane(&w, task(&id).at("link").s("pane"));
    let why = refused(&["report", &id, "--state", "blocked", "--motif", "attente-resultat"]);
    assert!(why.contains("attends toi-même ; report --state working --eta <minutes> ; le board te réveille à cette heure"), "{why}");
    let start = sw::clock::now();
    sw::clock::set(Some(start));
    let p = task(&id).at("link").t("pane");
    ok(&["report", &id, "--state", "working", "--eta", "2"]);
    says(&file, start + 1, "J'attends le résultat.");
    pane(&w, &id, "done", true);
    reported(&id, &file);
    settle(&id);
    assert_eq!(task(&id).s("stage"), "working");
    sw::clock::advance(119_999);
    sw::keeper::tick_once(&w.socket, false);
    assert_eq!(prompts(&w, &p).len(), 1);
    sw::clock::advance(1);
    sw::keeper::tick_once(&w.socket, false);
    let sent = prompts(&w, &p);
    assert_eq!(sent.len(), 2, "{sent:?}");
    assert!(sent[1].contains("l'heure prévue est passée, relève ton résultat"));
    sw::clock::advance(60_000);
    sw::keeper::tick_once(&w.socket, false);
    assert_eq!(prompts(&w, &p), sent);
}

#[test]
fn a_fresh_report_replaces_the_eta_and_a_reply_cancels_it() {
    let w = world();
    let (id, _) = at_work(&w, false, 2);
    let p = task(&id).at("link").t("pane");
    in_pane(&w, &p);
    sw::clock::set(Some(sw::clock::now()));
    ok(&["report", &id, "--state", "working", "--eta", "1"]);
    sw::clock::advance(10_000);
    ok(&["report", &id, "--state", "working", "--eta", "3"]);
    sw::clock::advance(50_000);
    sw::keeper::tick_once(&w.socket, false);
    assert_eq!(prompts(&w, &p).len(), 1, "the first ETA was replaced");
    in_pane(&w, "");
    ok(&["tell", &id, "The result is already in."]);
    sw::clock::advance(180_000);
    sw::keeper::tick_once(&w.socket, false);
    let sent = prompts(&w, &p);
    assert!(sent.iter().any(|line| line.contains("The result is already in.")), "{sent:?}");
    assert!(sent.iter().all(|line| !line.contains("relève ton résultat")), "{sent:?}");
}

struct RescheduleDuringDelivery {
    inner: Rc<herdr::FakeHerdr>,
    task: String,
    reports: &'static [&'static str],
    finish: bool,
    fail: bool,
}
impl Fake for RescheduleDuringDelivery {
    fn run(&self, args: &[String], input: &str) -> Ran {
        if args.get(..2) == Some(&["agent".into(), "prompt".into()]) && args.last().is_some_and(|text| text.contains("relève ton résultat")) {
            for eta in self.reports {
                ok(&["report", &self.task, "--state", "working", "--eta", eta, "--msg", "New report"]);
            }
            if self.finish { ready(&self.task); }
            if self.fail {
                return Ran { status: 1, stdout: String::new(), stderr: json!({"error": {"code": "pane_not_found", "message": "Pane gone"}}).to_string() };
            }
        }
        self.inner.run(args, input)
    }
}

#[test]
fn review_103_failed_delivery_preserves_the_newer_eta() {
    let w = world();
    let (id, _) = at_work(&w, false, 2);
    in_pane(&w, task(&id).at("link").s("pane"));
    sw::clock::set(Some(sw::clock::now()));
    ok(&["report", &id, "--state", "working", "--eta", "1"]);
    sw::clock::advance(60_000);
    sw::herdr::cli::set_fake(Some(Rc::new(RescheduleDuringDelivery {
        inner: w.fake.clone(), task: id.clone(), reports: &["3"], finish: false, fail: true,
    })));
    sw::keeper::tick_once(&w.socket, false);
    assert_eq!(task(&id).at("etaWake").i("at") - sw::clock::now(), 180_000, "the old deadline must not overwrite the newer one");
}

#[test]
fn review_103_only_an_unreplaced_failed_reminder_can_restore_its_deadline() {
    // Cross success/failure with no change, a shorter/later or same-time ETA, repeated reports, and a subsequent ready.
    let reports: &[&[&str]] = &[&[], &["0"], &["1"], &["3"], &["3", "0"], &["1", "3", "3"]];
    for fail in [false, true] {
        for finish in [false, true] {
            for &reports in reports {
                let w = world();
                let (id, _) = at_work(&w, false, 2);
                in_pane(&w, task(&id).at("link").s("pane"));
                sw::clock::set(Some(sw::clock::now()));
                ok(&["report", &id, "--state", "working", "--eta", "1", "--msg", "Old report"]);
                let old = task(&id).at("etaWake").clone();
                sw::clock::advance(60_000);
                let sent_at = sw::clock::now();
                sw::herdr::cli::set_fake(Some(Rc::new(RescheduleDuringDelivery {
                    inner: w.fake.clone(), task: id.clone(), reports, finish, fail,
                })));
                sw::keeper::tick_once(&w.socket, false);
                let t = task(&id);
                let expected = match (finish, reports.last(), fail) {
                    (true, _, _) | (false, None, false) => serde_json::Value::Null,
                    (false, None, true) => old.clone(),
                    (false, Some(mins), _) => json!({
                        "at": sent_at + mins.parse::<i64>().unwrap() * 60_000,
                        "report": old.i("report") + reports.len() as i64,
                    }),
                };
                assert_eq!(t.at("etaWake"), &expected, "failed={fail}, ready={finish}, reports={reports:?}");
                if finish { assert!(t.at("ready").is_object(), "{t:?}"); }
                if !finish && !reports.is_empty() { assert_eq!(t.s("msg"), "New report"); }
            }
        }
    }
}
