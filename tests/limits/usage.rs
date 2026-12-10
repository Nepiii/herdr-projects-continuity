//! The system banner, as on the board of 11/11/2026: four tasks Claude's weekly limit stopped with the same reset are one
//! line on top of the board ("Claude: weekly limit · back at 22:00 · 4 tasks stopped, they continue then"), in a group of
//! their own and not in "needs you", nobody told one by one; after the reset the board carries them on itself, one at a
//! time, oldest first, each told to look at where its work stands first (`limits.continue auto`), or leaves them to you
//! (`you`). The terminal board and the web board.
use crate::common;
use common::*;
use chrono::TimeZone;
#[allow(unused_imports)]
use chrono::Utc;
use serde_json::json;
use sw::json::*;
use sw::shown::states::{group_of, needs_you, LIMITED};

pub const WEEKLY: &str = "claude-2.1.322-weekly-usage-limit";
/// A moment of 11/11/2026 by the clock in Paris (UTC+1 then), the zone the recorded message names ("resets 10pm
/// (Europe/Paris)"), whatever this machine's zone is.
pub fn on_11_11(h: u32, m: u32) -> i64 { chrono::Utc.with_ymd_and_hms(2026, 11, 11, h, m, 0).unwrap().timestamp_millis() - 3_600_000 }
/// A moment as the banner says it on this machine.
pub fn hm(ms: i64) -> String { sw::shown::banner::at_time(ms, sw::clock::now()) }
/// Four tasks, each stopped by the weekly limit a minute after the one before (PRJ-8, FMNN8-1, DEMO-25, DEMO-16 on the
/// real board), and one that asks a real question.
fn eleven_eleven(settings: serde_json::Value) -> (World, Vec<String>, String) {
    let w = world_with(Opts { repo: true, settings, ..Default::default() });
    sw::clock::set(Some(on_11_11(15, 56)));
    let mut ids = vec![];
    for n in 1..=4 {
        w.script(json!({ "worker": [{ "files": { format!("f{n}.txt"): "half\n" }, "commit": "half the work", "ends": WEEKLY }] }));
        let id = w.add(&format!("Stopped {n}"));
        delegate(&id);
        settle(&id);
        ids.push(id);
        sw::clock::advance(60_000);
    }
    let asks = w.add("A real question");
    sw::store::tasks::set(&asks, json!({ "stage": "asks", "kind": "question", "msg": "Which of the two plans?", "agent": "claude", "app": "claude" })).unwrap();
    (w, ids, asks)
}
/// The lines over the board's header: the banner.
fn banner(b: &mut common::board::Board) -> Vec<String> { b.lines().into_iter().take_while(|l| !l.trim_start().starts_with("herdr-projects")).map(|l| l.trim().to_string()).collect() }

#[test]
fn four_tasks_one_weekly_limit_stopped_are_one_line_on_top_of_the_board_and_none_of_them_needs_you() {
    let (w, ids, asks) = eleven_eleven(json!({}));
    for id in &ids {
        let t = task(id);
        assert_eq!(t.s("stage"), "failed", "{}", t.at("failure"));
        let u = sw::limits::usage::of(&t).expect("a usage limit");
        assert_eq!((u.provider.as_str(), u.limit.as_str(), u.resets_at), ("Claude", "weekly limit", Some(on_11_11(22, 0))));
        let r = sw::shown::states::as_row(&row(id));
        assert_eq!(group_of(&r), LIMITED);
        assert!(!needs_you(&r));
        assert_eq!(sw::notify::event_of(&t), "", "not told one by one");
    }
    assert_eq!(group_of(&sw::shown::states::as_row(&row(&asks))), "needs you");
    let mut b = common::board::open(&w.root, 40);
    b.s.side = false;
    let text = b.text();
    assert_eq!(banner(&mut b), vec![format!("Claude: weekly limit · back at {} · 4 tasks stopped, they continue then", hm(on_11_11(22, 0)))], "{text}");
    assert!(b.lines()[0].contains("Claude: weekly limit"), "the first line of the board:\n{text}");
    assert!(text.contains("Needs you 1"), "{text}");
    assert!(text.contains("stopped by a usage limit"), "{text}");
    assert!(text.contains(&format!("Stopped by Claude's weekly limit · continues after {}", hm(on_11_11(22, 0)))), "{text}");
    // The web board shows the same line.
    let s = common::board::web(&w, "board", json!({}));
    let lines: Vec<String> = s.at("list").arr("banner").iter().map(|l| l.as_array().unwrap().iter().map(|p| p.t("t")).collect()).collect();
    assert_eq!(lines, vec![format!("Claude: weekly limit · back at {} · 4 tasks stopped, they continue then", hm(on_11_11(22, 0)))]);
    let groups: Vec<String> = s.at("list").arr("groups").iter().map(|g| g.t("name")).collect();
    assert!(groups.iter().any(|g| g == LIMITED), "{groups:?}");
}

#[test]
fn after_the_reset_the_board_carries_them_on_one_at_a_time_oldest_first_each_told_to_look_before_it_repeats_anything() {
    let (w, ids, _) = eleven_eleven(json!({}));
    let tick = || { sw::keeper::tick_once(&w.socket, false); for id in &ids { settle(id); } };
    tick();
    assert!(ids.iter().all(|id| task(id).s("stage") == "failed"), "nothing before the reset");
    sw::clock::set(Some(on_11_11(22, 2)));
    w.script(json!({ "worker": [{ "status": "working" }, { "status": "working" }, { "status": "working" }, { "status": "working" }] }));
    let mut told = vec![];
    for n in 0..4 {
        tick();
        let going: Vec<String> = ids.iter().filter(|id| task(id).s("stage") != "failed").cloned().collect();
        assert_eq!(going.len(), n + 1, "one more each pass: {going:?}");
        let new = going.iter().find(|id| !told.contains(*id)).unwrap().clone();
        assert_eq!(new, ids[n], "the oldest stop first");
        let said = prompts(&w, task(&new).at("link").s("pane")).last().cloned().unwrap_or_default();
        assert!(said.starts_with("You were stopped by your provider's usage limit (Claude: weekly limit), not by anything you did. The limit has reset."), "{said}");
        assert!(said.contains("check where things stand: your working folder, its git history, and GitHub (the task's branch and its pull request)"), "{said}");
        told.push(new);
    }
    let mut b = common::board::open(&w.root, 40);
    assert!(banner(&mut b).is_empty(), "the banner goes with the last of them:\n{}", b.text());
}

#[test]
fn one_that_hits_the_limit_again_holds_back_the_others_until_its_new_reset() {
    let (w, ids, _) = eleven_eleven(json!({}));
    sw::clock::set(Some(on_11_11(22, 2)));
    // The first one carried on hits the limit again: the limit is still on, so the others wait for its new reset.
    w.script(json!({ "worker": [{ "ends": WEEKLY }] }));
    sw::keeper::tick_once(&w.socket, false);
    settle(&ids[0]);
    let again = sw::limits::usage::of(&task(&ids[0])).expect("stopped again");
    assert_eq!(again.resets_at, Some(on_11_11(22, 0) + 86_400_000), "the next 10pm");
    for _ in 0..3 { sw::keeper::tick_once(&w.socket, false); }
    assert!(ids.iter().all(|id| task(id).s("stage") == "failed"), "nobody else goes on");
    let mut b = common::board::open(&w.root, 40);
    assert_eq!(banner(&mut b), vec![format!("Claude: weekly limit · back at {} · 4 tasks stopped, they continue then", hm(on_11_11(22, 0) + 86_400_000))], "the latest reset is when the limit is back");
}

#[test]
fn with_limits_continue_you_they_wait_for_your_retry_key_and_that_key_carries_one_on() {
    let (w, ids, _) = eleven_eleven(json!({ "limits.continue": "you" }));
    let mut b = common::board::open(&w.root, 40);
    assert_eq!(banner(&mut b), vec![format!("Claude: weekly limit · back at {} · 4 tasks stopped, they wait for your {}", hm(on_11_11(22, 0)), sw::board::keys::key_name("yes"))]);
    sw::clock::set(Some(on_11_11(23, 0)));
    for _ in 0..3 { sw::keeper::tick_once(&w.socket, false); }
    assert!(ids.iter().all(|id| task(id).s("stage") == "failed"), "the board does not carry them on");
    w.script(json!({ "worker": [{ "status": "working" }] }));
    let said = sw::actions::finish_line::retry(&ids[2]).unwrap().msg;
    assert_eq!(said, format!("{}: told the agent to continue after its Claude weekly limit", ids[2]));
    let told = prompts(&w, task(&ids[2]).at("link").s("pane")).last().cloned().unwrap_or_default();
    assert!(told.contains("The human said to carry on.") && told.contains("Then carry on with the task where you left off."), "{told}");
}

#[test]
fn the_reset_time_is_read_from_the_message_in_every_form_it_takes() {
    let at = on_11_11(15, 56);
    let r = |w: &str| sw::limits::usage::resets_at(w, at);
    assert_eq!(r("You've hit your weekly limit · resets 10pm (Europe/Paris)"), Some(on_11_11(22, 0)));
    assert_eq!(r("You've hit your session limit · resets 7:20pm (Europe/Paris)"), Some(on_11_11(19, 20)));
    assert_eq!(r("You've hit your session limit · resets 3pm (Europe/Paris)"), Some(on_11_11(15, 0) + 86_400_000), "3pm has passed: tomorrow's");
    assert_eq!(r("You've hit your weekly limit · resets Nov 13, 10pm (Europe/Paris)"), Some(on_11_11(22, 0) + 2 * 86_400_000));
    assert_eq!(r("You've hit your weekly limit · resets Fri 22:00 (Europe/Paris)"), Some(on_11_11(22, 0) + 2 * 86_400_000));
    // With no zone named, the time is this machine's, as the agent's program wrote it.
    let here = chrono::Local.timestamp_millis_opt(at).unwrap().date_naive().and_hms_opt(23, 59, 0).unwrap().and_local_timezone(chrono::Local).earliest().unwrap().timestamp_millis();
    assert_eq!(r("You've hit your session limit · resets 11:59pm").map(|x| (x - here) % 86_400_000), Some(0));
    assert_eq!(r("You've hit your usage limit. Upgrade to Pro or try again in 2 hours 5 minutes."), Some(at + 7_500_000));
    assert_eq!(r("Claude usage limit reached. Your limit will reset at 5pm (Europe/Paris)."), Some(on_11_11(17, 0)));
    assert_eq!(r("You've hit your weekly limit · resets …"), None, "not said in a way the board can read: nothing is guessed");
}

#[test]
fn a_failure_whose_agent_only_talked_of_a_limit_still_needs_you_and_an_old_stop_waits_for_you() {
    let w = world();
    sw::clock::set(Some(on_11_11(16, 0)));
    let talked = w.add("Refused");
    sw::store::tasks::set(&talked, json!({ "stage": "failed", "agent": "claude", "msg": "Agent stopped: The model refused to continue.", "failure": { "stage": "agent", "title": "Agent stopped", "detail": "The model refused to continue.\n\nIts last message:\nYesterday you've hit your weekly limit · resets 10pm, so I waited.", "at": on_11_11(15, 0) } })).unwrap();
    assert!(sw::limits::usage::of(&task(&talked)).is_none(), "the agent's own words are not the error");
    assert!(needs_you(&sw::shown::states::as_row(&row(&talked))));
    assert_eq!(sw::notify::event_of(&task(&talked)), "failed");
    // Stopped nine days ago: it stays with its limit, and waits for you.
    let old = w.add("Old stop");
    let at = on_11_11(15, 0) - 9 * 86_400_000;
    sw::store::tasks::set(&old, json!({ "stage": "failed", "agent": "claude", "msg": "Agent stopped: You've hit your weekly limit · resets 10pm (Europe/Paris)", "failure": { "stage": "agent", "title": "Agent stopped", "detail": "You've hit your weekly limit · resets 10pm (Europe/Paris)", "at": at } })).unwrap();
    assert_eq!(group_of(&sw::shown::states::as_row(&row(&old))), LIMITED);
    sw::keeper::tick_once(&w.socket, false);
    assert_eq!(task(&old).s("stage"), "failed", "not carried on by itself");
    let mut b = common::board::open(&w.root, 40);
    assert_eq!(banner(&mut b), vec![format!("Claude: weekly limit · back since {} · 1 task stopped, it waits for your {}", hm(on_11_11(22, 0) - 9 * 86_400_000), sw::board::keys::key_name("yes"))]);
}

#[test]
fn another_herdr_sessions_pass_leaves_them_alone_and_their_own_session_carries_them_on() {
    let (w, ids, _) = eleven_eleven(json!({}));
    sw::clock::set(Some(on_11_11(22, 2)));
    let rows = sw::flow::live::board_for(&w.socket);
    let asked = std::cell::RefCell::new(vec![]);
    sw::limits::usage_tick::usage_tick(&rows, "/elsewhere/herdr.sock", sw::clock::now(), &|id: &str| asked.borrow_mut().push(id.to_string()));
    assert!(asked.borrow().is_empty(), "another session's pass carries on none of this one's tasks");
    assert!(task(&ids[0]).at("usageContinued").is_null());
    w.script(json!({ "worker": [{ "status": "working" }] }));
    sw::keeper::tick_once(&w.socket, false);
    settle(&ids[0]);
    assert_ne!(task(&ids[0]).s("stage"), "failed", "its own session's pass does");
}

#[test]
fn a_reset_is_read_in_the_zone_its_message_names_whatever_this_machines_zone() {
    let at = 1_794_412_560_000; // 2026-11-11T15:56:00Z
    assert_eq!(sw::limits::usage::resets_at("You've hit your weekly limit · resets 10pm (Europe/Paris)", at), Some(1_794_430_800_000), "22:00 in Paris is 21:00 UTC");
    assert_eq!(sw::limits::usage::resets_at("You've hit your session limit · resets 7:20pm (America/New_York)", at), Some(1_794_442_800_000), "19:20 in New York is 00:20 UTC the next day");
    assert_eq!(sw::limits::usage::resets_at("You've hit your weekly limit · resets 10pm (Mars/Olympus_Mons)", at), None, "a zone this machine does not know: nothing is guessed");
}

#[test]
fn a_task_stopped_again_in_the_very_millisecond_it_was_carried_on_is_carried_on_after_its_new_reset() {
    let t = on_11_11(22, 2);
    let stop = |id: &str, at: i64, told: Option<i64>| { let mut r = json!({ "id": id, "agent": "claude", "app": "claude", "link": { "pane": "p1" }, "stage": "failed", "msg": "Agent stopped: You've hit your weekly limit · resets 10pm (Europe/Paris)", "failure": { "stage": "agent", "detail": "You've hit your weekly limit · resets 10pm (Europe/Paris)", "at": at } }); if let Some(x) = told { r["usageContinued"] = json!({ "at": x }); } obj(r) };
    // proj/1 was carried on at `t` and stopped again in that same millisecond; proj/2 stopped later.
    let rows = vec![stop("proj/1", t, Some(t)), stop("proj/2", t + 1000, None)];
    assert_eq!(sw::limits::usage_tick::next(&rows, t + 86_400_000 + 120_000), Some("proj/1".into()), "its new stop is a new one, and the oldest");
}

#[test]
fn the_sessions_of_one_machine_carry_them_on_one_at_a_time_together() {
    let (w, ids, _) = eleven_eleven(json!({}));
    sw::clock::set(Some(on_11_11(23, 0)));
    let now = sw::clock::now();
    let own = sw::flow::live::board_for(&w.socket);
    // A task of another session of this machine (its socket is there), as its rows read.
    let sock = w.base.join("b.sock");
    let _l = std::os::unix::net::UnixListener::bind(&sock).unwrap();
    let theirs = |more: serde_json::Value| { let mut r = json!({ "id": "proj/9", "agent": "claude", "app": "claude", "link": { "pane": "p9", "socket": sock.display().to_string() } }); for (k, v) in more.as_object().unwrap() { r[k] = v.clone(); } obj(r) };
    let asked = std::cell::RefCell::new(vec![]);
    let pass = |rows: &[Obj]| { asked.borrow_mut().clear(); sw::limits::usage_tick::usage_tick(rows, &w.socket, now, &|id: &str| asked.borrow_mut().push(id.to_string())); asked.borrow().clone() };
    // Told to carry on a second ago in the other session, not seen at work yet: this session waits.
    let told = [own.clone(), vec![theirs(json!({ "stage": "working", "usageContinued": { "at": now - 1000 } }))]].concat();
    assert!(pass(&told).is_empty(), "one at a time, across sessions");
    // Stopped again there by the same limit, now back at 23:30: this session waits for that too.
    let stop = json!({ "stage": "failed", "msg": "Agent stopped: You've hit your weekly limit · resets 11:30pm (Europe/Paris)", "failure": { "stage": "agent", "detail": "You've hit your weekly limit · resets 11:30pm (Europe/Paris)", "at": now - 60_000 } });
    assert!(pass(&[own.clone(), vec![theirs(stop.clone())]].concat()).is_empty(), "the latest reset of the limit holds every session back");
    // Its own oldest goes once nothing holds it back; a session that is gone holds nobody back.
    assert_eq!(pass(&own), vec![ids[0].clone()]);
    let mut gone = theirs(json!({ "stage": "failed", "msg": "Agent stopped: You've hit your weekly limit · resets 10pm (Europe/Paris)", "failure": { "stage": "agent", "detail": "You've hit your weekly limit · resets 10pm (Europe/Paris)", "at": on_11_11(15, 0) } }));
    gone.obj_mut("link").put("socket", "/nowhere/herdr.sock");
    assert_eq!(pass(&[own.clone(), vec![gone]].concat()), vec![ids[0].clone()]);
    // The other session's older stop is that session's to carry on: this pass leaves it, and carries on nobody else.
    let older = theirs(json!({ "stage": "failed", "msg": "Agent stopped: You've hit your weekly limit · resets 10pm (Europe/Paris)", "failure": { "stage": "agent", "detail": "You've hit your weekly limit · resets 10pm (Europe/Paris)", "at": on_11_11(15, 0) } }));
    assert!(pass(&[own, vec![older]].concat()).is_empty());
}

#[test]
fn a_keeper_started_in_another_session_carries_on_the_tasks_of_the_session_that_owns_them() {
    let (w, ids, _) = eleven_eleven(json!({}));
    sw::clock::set(Some(on_11_11(22, 2)));
    let other = w.base.join("b.sock");
    let _l = std::os::unix::net::UnixListener::bind(&other).unwrap();
    w.script(json!({ "worker": [{ "status": "working" }] }));
    // The keeper runs as session B and ticks session A, which owns the tasks.
    sw::herdr::cli::as_session(&other.display().to_string(), || sw::keeper::tick_once(&w.socket, false));
    settle(&ids[0]);
    let t = task(&ids[0]);
    assert_ne!(t.s("stage"), "failed", "{}", t.at("usageContinued"));
    assert!(t.at("usageContinued").at("failed").is_null(), "{}", t.at("usageContinued"));
}
