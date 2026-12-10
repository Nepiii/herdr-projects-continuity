//! What else the system banner says, and a row that needed a way on. A health check of yours (`health.checks`) that has
//! failed for more than an hour is a line with its machine and the first line it printed ("vm: boite-releve.service
//! failed · failing since 10/11 08:10"), on this machine's board and on the board of a machine that shows it. With
//! every machine shown, the usage limits of both are counted together. "The agent's terminal is gone" has its two ways
//! on: start its agent again, or finish it as it is. The terminal board and the web board.
use crate::common;
use chrono::TimeZone;
use common::*;
use serde_json::json;
use sw::board::update::{update, Event};
use sw::json::*;

fn at(d: u32, h: u32, m: u32) -> i64 { chrono::Local.with_ymd_and_hms(2026, 11, d, h, m, 0).earliest().unwrap().timestamp_millis() }
fn first_lines(b: &mut common::board::Board, n: usize) -> Vec<String> { b.lines().into_iter().take(n).map(|l| l.trim().to_string()).collect() }
/// Its terminal closed, and with it its workspace, which had nothing else; then the hook looks (hook/reconcile.rs).
fn gone(w: &World, pane: &str) {
    let ws = w.state().arr("panes").iter().find(|p| p.s("pane_id") == pane).map(|p| p.t("workspace_id")).unwrap_or_default();
    w.patch(|s| { s["panes"].as_array_mut().unwrap().retain(|p| p.s("pane_id") != pane); s["tabs"].as_array_mut().unwrap().retain(|t| t.s("workspace_id") != ws); s["workspaces"].as_array_mut().unwrap().retain(|x| x.s("workspace_id") != ws); });
    let id = sw::store::tasks::list(Default::default()).into_iter().find(|t| t.at("link").s("pane") == pane).map(|t| t.t("id")).unwrap();
    sw::hook::reconcile(&task(&id), &sw::herdr::Herdr::new(None));
}
fn web_banner(w: &World) -> Vec<String> { common::board::web(w, "board", json!({})).at("list").arr("banner").iter().map(|l| l.as_array().unwrap().iter().map(|p| p.t("t")).collect()).collect() }

#[test]
fn a_health_check_failing_for_more_than_an_hour_is_a_line_on_top_until_it_passes() {
    let w = world_with(Opts { repo: true, settings: json!({ "health.checks": "systemctl is-active boite-releve.service, true" }), ..Default::default() });
    sw::clock::set(Some(at(10, 8, 10)));
    let ok = std::rc::Rc::new(std::cell::Cell::new(false));
    let o = ok.clone();
    sw::health::fake_run(Some(Box::new(move |cmd| if cmd == "true" || o.get() { (true, String::new()) } else { (false, "failed".into()) })));
    sw::health::run_due();
    let host = sw::shown::words::clean(&sw::remote::check::hostname());
    for (mins, shown) in [(14, false), (30, false), (45, false), (61, true)] {
        sw::clock::set(Some(at(10, 8, 10) + mins * 60_000));
        sw::health::run_due();
        assert_eq!(sw::health::incidents(sw::clock::now()).len(), usize::from(shown), "after {mins}m");
    }
    // Run at most every 15 minutes: the run at 14 minutes was not one.
    let line = format!("{host}: systemctl is-active boite-releve.service: failed · failing since 10/11 08:10");
    let mut b = common::board::open(&w.root, 40);
    assert_eq!(first_lines(&mut b, 1), vec![line.clone()], "{}", b.text());
    assert_eq!(web_banner(&w), vec![line.clone()]);
    // Another machine that shows this one is sent it, as moments.
    let sent = sw::remote::remote_list();
    assert_eq!(sent.arr("health").iter().map(|h| (h.t("cmd"), h.t("line"), h.i("since"))).collect::<Vec<_>>(), vec![("systemctl is-active boite-releve.service".to_string(), "failed".to_string(), at(10, 8, 10))]);
    ok.set(true);
    sw::clock::advance(15 * 60_000);
    sw::health::run_due();
    assert!(sw::health::incidents(sw::clock::now()).is_empty());
    let mut b = common::board::open(&w.root, 40);
    assert!(!b.text().contains("failing since"), "{}", b.text());
    sw::health::fake_run(None);
}

#[test]
fn with_every_machine_shown_the_banner_merges_both_machines_limits_and_says_the_others_health() {
    let w = world_with(Opts { repo: true, settings: json!({ "board.machines": "vm" }), ..Default::default() });
    sw::clock::set(Some(crate::limits::usage::on_11_11(16, 0)));
    let stop = json!({ "stage": "failed", "agent": "claude", "app": "claude", "msg": "Agent stopped: You've hit your weekly limit · resets 10pm (Europe/Paris)", "failure": { "stage": "agent", "title": "Agent stopped", "detail": "You've hit your weekly limit · resets 10pm (Europe/Paris)", "agentCanFix": true, "at": at(11, 15, 56) } });
    for n in 1..=2 { let id = w.add(&format!("Mine {n}")); sw::store::tasks::set(&id, stop.clone()).unwrap(); }
    let mut b = common::board::open(&w.root, 40);
    b.s.side = false;
    update(&mut b.s, Event::Machines(sw::remote::machines()));
    // The VM's own program says what its rows are: two stopped by the same limit, and its failing check.
    let theirs = |id: &str| json!({ "id": id, "title": id, "state": "error", "stage": "failed", "agent": "claude", "at": at(11, 15, 57), "created": 1, "usageStop": { "provider": "Claude", "limit": "weekly limit", "resetsAt": crate::limits::usage::on_11_11(22, 0), "at": at(11, 15, 57), "auto": true } });
    update(&mut b.s, Event::Remote { label: "vm".into(), answer: Ok(json!({ "host": "vm", "version": "1.2.27", "tasks": [theirs("exp/25"), theirs("exp/16")], "health": [{ "cmd": "systemctl is-active boite-releve.service", "line": "boite-releve.service failed", "since": at(10, 8, 10) }] })) });
    b.s.scope = "*".into();
    sw::board::update::list::relist(&mut b.s);
    let text = b.text();
    assert_eq!(first_lines(&mut b, 2), vec![format!("Claude: weekly limit · back at {} · 4 tasks stopped, they continue then", crate::limits::usage::hm(crate::limits::usage::on_11_11(22, 0))), "vm: boite-releve.service failed · failing since 10/11 08:10".to_string()], "{text}");
    // This machine alone: its own two.
    b.s.scope = String::new();
    sw::board::update::list::relist(&mut b.s);
    assert_eq!(first_lines(&mut b, 1), vec![format!("Claude: weekly limit · back at {} · 2 tasks stopped, they continue then", crate::limits::usage::hm(crate::limits::usage::on_11_11(22, 0)))]);
}

#[test]
fn a_task_whose_agents_terminal_is_gone_has_its_two_ways_on_in_its_row() {
    let w = world_with(Opts { repo: true, settings: json!({ "review.when": "never" }), ..Default::default() });
    w.script(json!({ "worker": [{ "status": "working" }, { "status": "working" }] }));
    let id = w.add("DEMO-23");
    delegate(&id);
    let pane = settle(&id).at("link").t("pane");
    gone(&w, &pane);
    let r = row(&id);
    assert_eq!((r.s("state"), r.s("note"), r.b("terminalGone")), ("error", "The agent's terminal is gone", true));
    let mut b = common::board::open(&w.root, 40);
    b.s.side = false;
    let text = b.text();
    let hints = b.lines().last().cloned().unwrap_or_default();
    assert!(hints.contains(&format!("{} start its agent again", sw::board::keys::key_name("sendBack"))) && hints.contains(&format!("{} finish it as it is", sw::board::keys::key_name("yes"))), "{text}");
    // The web board offers the same two, as buttons.
    let s = common::board::web(&w, "pick", json!({ "id": id }));
    let buttons: Vec<(String, String)> = s.arr("actions").iter().map(|b| (b.t("id"), b.t("label"))).collect();
    assert!(buttons.iter().any(|(i, l)| i == "sendBack" && l.contains("start its agent again")) && buttons.iter().any(|(i, l)| i == "yes" && l.contains("finish it as it is")), "{buttons:?}");
    // Start its agent again: a new terminal in its workspace, its conversation resumed.
    let said = sw::actions::finish_line::retry(&id).unwrap().msg;
    assert_eq!(said, format!("{id}: starting its agent again"));
    let t = settle(&id);
    assert_ne!(t.at("link").s("pane"), pane);
    assert_eq!(row(&id).s("state"), "working", "{}", row(&id).s("note"));
    assert_eq!(starts(&w).len(), 2);
}

#[test]
fn a_task_whose_agents_terminal_is_gone_can_be_finished_as_it_is() {
    let w = world_with(Opts { repo: true, settings: json!({ "review.when": "never" }), ..Default::default() });
    w.script(json!({ "worker": [{ "files": { "f.txt": "v1\n" }, "commit": "v1", "status": "working" }] }));
    let id = w.add("DEMO-23");
    delegate(&id);
    let pane = settle(&id).at("link").t("pane");
    gone(&w, &pane);
    let said = sw::actions::finish_line::finish_anyway(&id).unwrap().msg;
    assert_eq!(said, format!("{id}: finishing with what its agent said last"));
    assert_ne!(settle(&id).s("stage"), "working");
}

#[test]
fn every_incident_shows_where_there_is_room_and_a_short_window_says_how_many_more() {
    let checks: Vec<String> = (1..=6).map(|n| format!("check{n}")).collect();
    let w = world_with(Opts { repo: true, settings: json!({ "health.checks": checks.join(", ") }), ..Default::default() });
    sw::clock::set(Some(at(10, 8, 10)));
    sw::health::fake_run(Some(Box::new(|cmd| (false, format!("{cmd} is down")))));
    sw::health::run_due();
    sw::clock::advance(61 * 60_000);
    sw::health::run_due();
    sw::health::fake_run(None);
    let mut b = common::board::open(&w.root, 40);
    let top = first_lines(&mut b, 6);
    for (n, l) in top.iter().enumerate() { assert!(l.contains(&format!("check{} is down", n + 1)), "{top:?}"); }
    let mut small = common::board::open(&w.root, 14);
    let text = small.text();
    assert!(text.contains("more incidents (the web board shows them all, or a taller window)"), "{text}");
    assert_eq!(web_banner(&w).len(), 6);
}
