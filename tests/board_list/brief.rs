//! A project's brief (docs/PROJECT.md): read from its top part (full, partial, unreadable, none), its working days left
//! counted Monday to Friday from today through the deadline, and shown on the project's row grouped by repo: `due 06/12
//! · 18 working days left · 3/6 deliverables · next: …`, the deadline in yellow when it is past or within 5 working days.
//! Another machine sends its repos' briefs with its list, and its project coordinator is given it when it starts or
//! wakes.
use crate::common;
use chrono::{NaiveDate, TimeZone};
use common::board::{open, Board};
use common::pilot::*;
use common::*;
use serde_json::{json, Value};
use sw::board::update::{update, Event};
use sw::brief::days::{due, left, soon, Due};
use sw::brief::{parse, Brief};
use sw::json::*;
use sw::shown::ink::Ink;

const FULL: &str = "---\ngoal: Version 2 shipped and accepted (search and checkout)\ndeadline: 2027-12-06\ndeliverables:\n  - L1 Search in catalog: done\n  - L2 Checkout payments: to frame\n  - L3 Shipping: Done\n  - L4 Exports: delivered\n  - L5 Alerts\n  - L6 Acceptance: to do\nnext: DEMO-16 (Acme build) stopped by the usage limit\n---\n\n# Acme demo-board\n\nFree text, as long as it likes.\n";
fn day(y: i32, m: u32, d: u32) -> NaiveDate { NaiveDate::from_ymd_opt(y, m, d).unwrap() }
/// Midday on that day here: the same date whatever the time zone the tests run in.
fn noon(y: i32, m: u32, d: u32) -> i64 { chrono::Local.with_ymd_and_hms(y, m, d, 12, 0, 0).earliest().unwrap().timestamp_millis() }
fn brief_in(root: &std::path::Path, text: &str) { std::fs::create_dir_all(root.join("docs")).unwrap(); std::fs::write(root.join("docs/PROJECT.md"), text).unwrap(); }
/// The board grouped by repo, wide enough for a whole brief, and the line of the project `repo`'s row.
fn by_repo(b: &mut Board) { b.s.side = false; if !b.s.by_repo { b.press(&["alt+s"]); } assert!(b.s.by_repo); }
fn row_of(b: &mut Board, repo: &str) -> String {
    let lines = b.screen(200);
    lines.iter().find(|l| { let n = l.trim_start().trim_start_matches(['▌', '○', '◐', '▾', '▸', ' ']); n == repo || n.starts_with(&format!("{repo} ")) }).cloned().unwrap_or_else(|| panic!("no row for {repo}:\n{}", lines.join("\n")))
}

#[test]
fn a_full_brief_a_partial_one_an_unreadable_one_and_none() {
    let b = parse(FULL);
    assert_eq!(b.goal, "Version 2 shipped and accepted (search and checkout)");
    assert_eq!(b.deadline, Some(day(2027, 12, 6)));
    assert_eq!(b.deliverables[0], ("L1 Search in catalog".to_string(), "done".to_string()));
    assert_eq!(b.deliverables[4], ("L5 Alerts".to_string(), String::new()), "a name alone has no status yet");
    assert_eq!(b.done(), (3, 6), "done, Done and delivered count; a status still to come does not");
    assert_eq!(b.next, "DEMO-16 (Acme build) stopped by the usage limit");
    assert!(!b.unreadable);
    // Partial: any field may be missing, and one the board does not know is passed over.
    let p = parse("---\nnext: Write the import\nowner: Jean\n---\n");
    assert_eq!(p, Brief { next: "Write the import".into(), ..Default::default() });
    assert_eq!(parse("---\n---\nonly text\n"), Brief::default());
    // Unreadable: no top part, one never closed, YAML that does not read, a top part that is not a mapping, a deadline
    // that is no date, deliverables that are not a list.
    for bad in ["# Just a title\n\ngoal: x\n", "---\ngoal: x\n", "---\ngoal: [x\n---\n", "---\n- a\n- b\n---\n", "---\ndeadline: 7/12\n---\n", "---\ndeadline: 2026-02-30\n---\n", "---\ndeliverables: three\n---\n", "---\ngoal:\n  a: b\n---\n", ""] {
        assert!(parse(bad).unreadable, "{bad:?} should be unreadable");
    }
    // A deliverable written as a name and a status.
    let n = parse("---\ndeliverables:\n  - name: L1 Reading\n    status: done\n  - name: L2 Drafts\n---\n");
    assert_eq!(n.deliverables, vec![("L1 Reading".to_string(), "done".to_string()), ("L2 Drafts".to_string(), String::new())]);
    assert!(parse("---\ndeliverables:\n  - name: L1\n    owner: Jean\n---\n").unreadable);
    // A deadline in another year says its year.
    let later = Brief { deadline: Some(day(2027, 1, 8)), ..Default::default() };
    assert_eq!(sw::brief::words::row(&later, day(2026, 12, 21)), vec![("due 08/01/2027 · 15 working days left".to_string(), false)]);
    assert_eq!(sw::brief::words::row(&Brief::default(), day(2026, 12, 21)), vec![], "a brief that says none of it: nothing on the row");
    // A date not written YYYY-MM-DD (a sign, a year of more than four digits, no zeros) is unreadable, never a panic.
    for bad in ["+262142-12-31", "262142-12-31", "2026-1-7", " 2027-12-06x"] { assert!(parse(&format!("---\ndeadline: {bad}\n---\n")).unreadable, "{bad}"); }
    assert!(Brief::read_json(&json!({ "deadline": "+262142-12-31" })).unreadable);
    let far = Brief { deadline: Some(day(9999, 12, 31)), ..Default::default() };
    assert_eq!(sw::brief::words::row(&far, day(2027, 11, 11)).len(), 1);
    // As another machine sends it, and back.
    assert_eq!(Brief::read_json(&b.json()), b);
    assert!(Brief::read_json(&json!({ "unreadable": true })).unreadable);
    assert!(Brief::read_json(&json!("nonsense")).unreadable);
    // On disk: none where there is no file; a file that is not text is unreadable.
    let w = world();
    assert_eq!(sw::brief::read(&w.root), None);
    // Free text as long as it likes: only the top part is read, from the start of the file.
    brief_in(&w.root, &format!("{FULL}{}", "x".repeat(300 * 1024)));
    assert_eq!(sw::brief::read(&w.root).unwrap(), b);
    brief_in(&w.root, &format!("{FULL}{}", "é".repeat(200 * 1024)));
    assert_eq!(sw::brief::read(&w.root).unwrap(), b, "a cut in the middle of a character after the top part");
    brief_in(&w.root, &format!("---\ngoal: x\n{}", "y".repeat(300 * 1024)));
    assert!(sw::brief::read(&w.root).unwrap().unreadable, "a top part with no end in the first 256 KiB");
    std::fs::create_dir_all(w.root.join("docs")).unwrap();
    std::fs::write(w.root.join("docs/PROJECT.md"), [0xff, 0xfe, 0x00]).unwrap();
    assert!(sw::brief::read(&w.root).unwrap().unreadable);
}

#[test]
fn working_days_count_monday_to_friday_from_today_through_the_deadline() {
    // Thursday 11/11 to Monday 6/12: today and the deadline both count.
    assert_eq!(left(day(2027, 11, 11), day(2027, 12, 6)), 18);
    let mon = day(2026, 11, 16);
    assert_eq!(due(mon, mon), Due::Today);
    assert_eq!(due(mon, day(2026, 11, 20)), Due::Left(5), "Monday to Friday of the same week");
    assert!(soon(Due::Left(5)), "within 5 working days is a warning");
    assert_eq!(due(mon, day(2026, 11, 23)), Due::Left(6));
    assert!(!soon(Due::Left(6)));
    // A deadline on a weekend: the working days before it. From the Saturday itself, none.
    assert_eq!(due(mon, day(2026, 11, 22)), Due::Left(5));
    assert_eq!(due(day(2026, 11, 21), day(2026, 11, 22)), Due::Left(0));
    assert!(soon(Due::Left(0)));
    assert_eq!(due(mon, day(2026, 11, 15)), Due::Past, "yesterday");
    assert!(soon(Due::Past) && soon(Due::Today));
    assert_eq!(left(mon, day(2026, 11, 15)), 0);
    assert_eq!(left(day(2026, 12, 31), day(2027, 1, 4)), 3, "across a year");
}

#[test]
fn the_projects_row_says_its_deadline_deliverables_and_next_and_warns_within_five_working_days() {
    let w = world();
    w.add("Something");
    sw::clock::set(Some(noon(2027, 11, 11)));
    let mut b = open(&w.root, 30);
    by_repo(&mut b);
    let before = row_of(&mut b, "proj");
    assert!(!before.contains("due") && !before.contains("brief"), "no brief, the row as before: {before}");
    brief_in(&w.root, FULL);
    b.load();
    let row = row_of(&mut b, "proj");
    assert!(row.contains(" · due 06/12 · 18 working days left · 3/6 deliverables · next: DEMO-16 (Acme build) stopped by the usage limit"), "{row}");
    let ink_of = |b: &mut Board, words: &str| b.inked(200).iter().flat_map(|l| l.0.clone()).find(|p| p.t.contains(words)).map(|p| p.c).unwrap_or_else(|| panic!("no {words}"));
    assert_eq!(ink_of(&mut b, "18 working days left"), Ink::Muted);
    // Within 5 working days: the deadline part is a warning, the rest stays dimmed.
    sw::clock::set(Some(noon(2027, 11, 30)));
    b.load();
    let row = row_of(&mut b, "proj");
    assert!(row.contains("due 06/12 · 5 working days left"), "{row}");
    assert_eq!(ink_of(&mut b, "5 working days left"), Ink::Yellow);
    assert_eq!(ink_of(&mut b, "3/6 deliverables"), Ink::Muted);
    sw::clock::set(Some(noon(2027, 12, 6)));
    b.load();
    assert!(row_of(&mut b, "proj").contains(" · due today · 3/6"));
    sw::clock::set(Some(noon(2027, 12, 7)));
    b.load();
    assert!(row_of(&mut b, "proj").contains(" · due 06/12 · overdue · 3/6"));
    assert_eq!(ink_of(&mut b, "overdue"), Ink::Yellow);
    // A partial brief says what it has; an unreadable one says so, never an error.
    brief_in(&w.root, "---\nnext: Write the import\n---\n");
    b.load();
    let row = row_of(&mut b, "proj");
    assert!(row.contains(" · next: Write the import") && !row.contains("due"), "{row}");
    brief_in(&w.root, "no top part at all\n");
    b.load();
    assert!(row_of(&mut b, "proj").contains(" · brief unreadable"));
    // A narrow board cuts the row's end, the next step first; its name stays.
    brief_in(&w.root, FULL);
    b.load();
    let narrow = b.screen(60);
    let line = narrow.iter().find(|l| l.contains("proj") && l.contains("due")).unwrap_or_else(|| panic!("{}", narrow.join("\n")));
    assert!(sw::text::width(line) <= 60 && line.contains("due 06/12"), "{line}");
    // Folded, it still says what it holds, before the brief.
    let id = "head:repo\t\tproj".to_string();
    b.s.folded.insert(id.clone());
    sw::board::update::list::relist(&mut b.s);
    let row = row_of(&mut b, "proj");
    assert!(row.contains("proj · PRJ  1 task · due 06/12 · overdue"), "{row}");
    b.s.folded.retain(|x| *x != id);
    sw::board::update::list::relist(&mut b.s);
    // The web board draws the same words, the warning in its yellow.
    sw::clock::set(Some(noon(2027, 11, 30)));
    common::board::web(&w, "press", json!({ "id": "byRepo" }));
    let web = common::board::web(&w, "board", json!({}));
    let words: Vec<Value> = web.at("list").arr("groups").iter().filter(|g| g.b("repo")).flat_map(|g| g.arr("words").to_vec()).collect();
    assert!(words.iter().any(|p| p.s("t") == "due 06/12 · 5 working days left" && p.s("c") == "yellow"), "{words:?}");
    assert!(words.iter().any(|p| p.s("t").contains("3/6 deliverables")), "{words:?}");
    // Grouped by status, there is no project's row: nothing of it shows.
    b.press(&["alt+s"]);
    assert!(!b.screen(200).join("\n").contains("working days left"));
}

#[test]
fn another_machines_repo_shows_the_brief_it_sent_with_its_days_counted_here() {
    let w = world_with(Opts { repo: true, settings: json!({ "board.machines": "vm" }), ..Default::default() });
    w.add("Mine");
    sw::clock::set(Some(noon(2027, 11, 11)));
    // This machine sends its repos' briefs with its list, as read: the deadline a date.
    brief_in(&w.root, FULL);
    let sent = sw::remote::remote_list();
    assert_eq!(sent.at("briefs").at("proj").at("deadline"), &json!("2027-12-06"));
    assert_eq!(sent.at("briefs").at("proj").arr("deliverables").len(), 6);
    let mut b = open(&w.root, 40);
    b.s.side = false;
    update(&mut b.s, Event::Machines(sw::remote::machines()));
    let task = |id: &str| json!({ "id": id, "title": id, "state": "idle", "stage": "todo", "at": 1, "created": 1 });
    let theirs = json!({ "deadline": "2027-11-25", "deliverables": [{ "name": "Balance", "status": "done" }, { "name": "Checks", "status": "" }], "next": "Send the balance" });
    update(&mut b.s, Event::Remote { label: "vm".into(), answer: Ok(json!({ "host": "vm", "version": "1.2.28", "tasks": [task("ctrl/3"), task("exp/16")], "briefs": { "ctrl": theirs, "exp": { "unreadable": true } } })) });
    for _ in 0..4 { if b.s.scope == "*" { break; } b.press(&["alt+m"]); }
    assert_eq!(b.s.scope, "*");
    by_repo(&mut b);
    sw::board::update::list::relist(&mut b.s);
    let row = row_of(&mut b, "ctrl");
    assert!(row.contains(" · due 25/11 · 11 working days left · 1/2 deliverables · next: Send the balance"), "{row}");
    assert!(row_of(&mut b, "exp").contains(" · brief unreadable"));
    assert!(row_of(&mut b, "proj").contains(" · due 06/12 · 18 working days left"), "this machine's own");
    // A machine that sends none (an older version, or one that could not be read) shows none.
    update(&mut b.s, Event::Remote { label: "vm".into(), answer: Ok(json!({ "host": "vm", "version": "1.2.20", "tasks": [task("ctrl/3")] })) });
    sw::board::update::list::relist(&mut b.s);
    assert!(!row_of(&mut b, "ctrl").contains("due"));
}

#[test]
fn the_project_coordinator_is_given_the_brief_when_it_starts_and_when_it_wakes() {
    let w = pilot_world();
    sw::clock::set(Some(noon(2027, 11, 11)));
    let co = proj(&w);
    brief_in(&w.root, FULL);
    ok(&["autopilot", "on", "--project", "proj", "--goal", "Version 2", "--autopilot.every", "1h"]);
    tick(&w);
    let p = prompts_of(&w, &co);
    assert_eq!(p.len(), 1);
    assert!(p[0].starts_with("Autopilot: Turned on\n\n[This repo's project brief (docs/PROJECT.md"), "a wake keeps its first words: {}", p[0]);
    assert!(p[0].contains("goal: Version 2 shipped and accepted (search and checkout) · deadline: 2027-12-06 (18 working days left, today included) · deliverables, 3 of 6 done: L1 Search in catalog: done; L2 Checkout payments: to frame;") && p[0].contains("next: DEMO-16 (Acme build) stopped by the usage limit"), "{}", p[0]);
    tick(&w);
    // Your own message to it while it runs: no brief again.
    sw::coordinator::requests::send(&w.root, "how is it going?", false, "", co.clone()).unwrap();
    tick(&w);
    let p = prompts_of(&w, &co);
    assert_eq!(p.last().unwrap(), "how is it going?", "{p:?}");
    // The next wake of the running coordinator reads it again, as it stands then; its chat shows the wake alone.
    end_turn(&w, &co);
    brief_in(&w.root, "---\nnext: Ship L2\n---\n");
    for _ in 0..3 { minutes(61); tick(&w); end_turn(&w, &co); }
    let p = prompts_of(&w, &co);
    let wake = p.iter().rev().find(|x| x.starts_with("Autopilot:")).unwrap();
    assert!(p.iter().filter(|x| x.starts_with("Autopilot:")).count() >= 2 && wake.contains("next: Ship L2") && !wake.contains("DEMO-16"), "{p:?}");
    assert_eq!(sw::coordinator::brief::without_brief(wake), "Autopilot: Regular check-in", "what its chat shows of the wake");
    // A long list is named up to 30, the rest counted.
    let many: String = (1..=32).map(|n| format!("  - D{n}: done\n")).collect();
    brief_in(&w.root, &format!("---\ndeliverables:\n{many}---\n"));
    let line = sw::coordinator::brief::with_brief(&co, None).unwrap();
    assert!(line.contains("deliverables, 32 of 32 done: D1: done;") && line.contains("D30: done; and 2 more in the file") && !line.contains("D31"), "{line}");
    // Each time it is read as it stands then.
    brief_in(&w.root, "not a brief\n");
    let line = sw::coordinator::brief::with_brief(&co, None).unwrap();
    assert!(line.contains("its top part could not be read"), "{line}");
    // Another coordinator, and a repo with no brief: nothing more.
    assert_eq!(sw::coordinator::brief::with_brief(&sw::coordinator::co::Co::top(&w.socket), None), None);
    std::fs::remove_file(w.root.join("docs/PROJECT.md")).unwrap();
    assert_eq!(sw::coordinator::brief::with_brief(&co, Some("[x]".into())), Some("[x]".into()));
}

#[test]
fn a_project_coordinator_started_by_your_message_is_given_the_brief_with_it() {
    let w = pilot_world();
    sw::clock::set(Some(noon(2027, 11, 11)));
    let co = proj(&w);
    brief_in(&w.root, "---\ndeadline: 2027-11-17\n---\n");
    sw::coordinator::requests::send(&w.root, "what next?", false, "", co.clone()).unwrap();
    tick(&w);
    let p = prompts_of(&w, &co);
    assert_eq!(p.len(), 1);
    assert!(p[0].starts_with("[This repo's project brief (docs/PROJECT.md") && p[0].contains("deadline: 2027-11-17 (5 working days left, today included)") && p[0].ends_with("]\n\nwhat next?"), "{}", p[0]);
    // Its chat shows your words as you typed them, without the brief (coordinator/look.rs: bare).
    assert_eq!(sw::coordinator::brief::without_brief(&p[0]), "what next?");
    assert_eq!(sw::coordinator::brief::without_brief("what next?\n\nand then?"), "what next?\n\nand then?");
}

#[test]
fn a_start_held_by_a_dialog_still_gives_the_brief_with_the_first_message_typed_in() {
    let w = pilot_world();
    sw::clock::set(Some(noon(2027, 11, 11)));
    let co = proj(&w);
    brief_in(&w.root, "---\nnext: Ship L2\n---\n");
    w.patch(|s| s["dialogs"]["claude"] = json!(1)); // a first-run dialog holds the start: nothing is typed in yet
    sw::coordinator::requests::send(&w.root, "what next?", false, "", co.clone()).unwrap();
    tick(&w);
    assert!(prompts_of(&w, &co).is_empty());
    // You answer the dialog; the next tick types the waiting words in, with the brief.
    w.patch(|s| { for p in s["panes"].as_array_mut().unwrap() { if p.at("agent").is_object() { p["agent"]["status"] = json!("idle"); } } });
    minutes(1); tick(&w);
    let p = prompts_of(&w, &co);
    assert_eq!(p.len(), 1, "{p:?}");
    assert!(p[0].contains("next: Ship L2") && p[0].ends_with("what next?"), "{}", p[0]);
}
