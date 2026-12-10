//! The terminal board opens a task with its whole question, accepts a reply, and shows the PR jobs and shortcuts.
use super::buttons::{button, click_at};
use crate::common;
use common::{board::open, *};
use serde_json::json;
use sw::board::{job::{Job, Done, Then}, keys::K, update::{update, Effect, Event}, view::key_hits::Action};
use sw::json::{Js, JsMut, Obj};

fn patch(id: &str, change: impl FnOnce(&mut Obj)) {
    sw::store::tasks::update(id, |t| { change(t); Ok(sw::store::tasks::Change::Write) }).unwrap();
}

#[test]
fn hint_clicks_use_the_same_editor_submit_and_menu_navigation_as_keys() {
    let w = world();
    let id = w.add("Fix the login");
    let mut b = open(&w.root, 44);
    b.s.sel = id.clone(); b.load();
    let click_hint = |b: &mut common::board::Board, key| {
        b.lines();
        let h = b.s.key_hits.iter().find(|h| matches!(h.action, Action::Key(k) if k == key)).copied().unwrap_or_else(|| panic!("missing {key:?}: {}", b.text()));
        click_at(b, h.from, h.row)
    };
    click_hint(&mut b, K::Menu);
    assert!(b.s.menu.is_some());
    click_hint(&mut b, K::Talk);
    assert!(b.s.menu.is_none() && b.s.reply);
    b.typed("ligne 1");
    click_hint(&mut b, K::Newline);
    b.typed("ligne 2");
    let submitted = click_hint(&mut b, K::Enter);
    assert!(submitted.iter().any(|e| matches!(e, Effect::Run(Job::Tell { id: to, text, .. }) if to == &id && text == "ligne 1\nligne 2")), "{submitted:?}");
}

#[test]
fn clicking_a_scrolled_menu_shortcut_opens_the_task() {
    let w = world();
    let id = w.add("Fix the login");
    let mut b = open(&w.root, 20);
    b.s.sel = id; b.load();
    b.press(&["?"]);
    let position = sw::board::update::menu::items(&b.s).iter().position(|it| it.id == K::Panel).unwrap();
    for _ in 0..=position { b.press(&["down"]); }
    b.lines();
    let h = b.s.key_hits.iter().find(|h| matches!(h.action, Action::Menu(n) if n == position)).copied().unwrap();
    click_at(&mut b, h.from, h.row);
    assert!(b.s.full && b.s.menu.is_none());
}

#[test]
fn approval_and_detail_buttons_both_fit_at_sixty_columns_with_a_pane() {
    let w = world();
    let id = w.add("Ready with an agent");
    patch(&id, |t| {
        t.put("stage", "approval");
        t.put("agent", "claude");
        t.put("link", json!({ "pane": "w3:p2" }));
        t.put("worktree", w.root_str());
    });
    let mut b = open(&w.root, 24);
    b.s.sel = id; b.load();
    b.cols = 60;
    let screen = b.text();
    for text in ["Approve", "Full task", " +"] { assert!(screen.contains(text), "{text}:\n{screen}"); }
    assert!(b.s.bar_hits.iter().any(|h| h.3 == K::Panel));
    assert!(b.s.bar_hits.iter().any(|h| h.3 == K::Yes));
    assert!(b.s.bar_hits.iter().any(|h| h.3 == K::Menu));
    let fx = button(&mut b, K::Yes);
    assert!(b.s.ask.is_some() && !fx.iter().any(|e| matches!(e, Effect::Run(Job::Approve { .. }))));
    b.lines();
    let cancel = b.s.key_hits.iter().find(|h| matches!(h.action, Action::Key(K::SayNo))).copied().unwrap();
    click_at(&mut b, cancel.from, cancel.row);
    assert!(b.s.ask.is_none());
    let fx = button(&mut b, K::Menu);
    b.run(fx);
    assert!(b.s.menu.is_some());
}

#[test]
fn full_page_wraps_the_question_and_exposes_ci_jobs_and_activity() {
    let w = world();
    let id = w.add("Boundary case");
    let pr = "https://github.com/example/project/pull/4";
    let question = format!("What should the default be?\n{}\nLast line of the question.", "Context fidèle au ticket. ".repeat(90));
    sw::actions::filing::report(&id, sw::actions::filing::Report {
        state: "blocked".into(), motif: Some("regle-metier".into()), msg: question, suggest: "Keep the file.".into(), ..Default::default()
    }).unwrap();
    patch(&id, |t| {
        t.put("agent", "claude");
        t.put("summary", "I compared both options.");
        t.put("pr", pr);
    });
    let mut b = open(&w.root, 75);
    b.s.sel = id.clone(); b.load();
    let fx = b.hold("enter");
    let request = fx.iter().find_map(|e| match e { Effect::Run(Job::InspectPr { request, .. }) => Some(*request), _ => None }).unwrap();
    let wrong = Then::PrDetails { id: id.clone(), pr: format!("{pr}0"), request, result: json!({ "jobs": [{"name": "From a different PR", "state": "FAILURE"}] }) };
    let _ = update(&mut b.s, Event::Done(Done::default().and(wrong)));
    assert!(b.s.ci.result.is_none());
    let result = json!({ "state": "OPEN", "head": "abc123", "jobs": [
        {"name": "Build Mac", "state": "SUCCESS"},
        {"name": "Build Linux", "state": "FAILURE"},
        {"name": "Tests", "state": "IN_PROGRESS"}
    ], "files": [{"path":"src/board.rs"}] });
    let _ = update(&mut b.s, Event::Done(Done::default().and(Then::PrDetails { id: id.clone(), pr: pr.into(), request, result })));
    let screen = b.screen(60).join("\n");
    for text in ["Task details", "Needs you", "Last line of the question.", "I compared both options.", "Keep the file.", "Build Mac", "Build Linux", "IN_PROGRESS"] {
        assert!(screen.contains(text), "{text}:\n{screen}");
    }
    b.press(&["pgdn"]);
    assert!(b.screen(60).join("\n").contains("src/board.rs"));
    b.press(&["pgup"]);
    patch(&id, |t| {
        t.put("stage", "merging");
        t.put("autoMerge", true);
        t.put("checksWait", json!({"since": sw::clock::now() - 90_000, "names":["Tests"]}));
    });
    b.load();
    let screen = b.screen(60).join("\n");
    assert!(screen.contains("⊛ GitHub CI") && screen.contains("Tests"), "{screen}");
}

#[test]
fn a_fresh_task_reply_arrives_in_the_board_chat_after_the_question() {
    let w = world();
    let id = w.add("Context for a queued task");
    w.script(json!({ "worker": [{ "status": "working" }] }));
    let mut b = open(&w.root, 40);
    b.s.sel = id.clone(); b.load();
    b.press(&["enter"]);
    b.typed("Quel livrable faut-il relire ?");
    b.press(&["enter"]);
    settle(&id);
    let t = task(&id);
    let prompt = prompts(&w, t.at("link").s("pane")).last().unwrap().clone();
    let file = std::path::PathBuf::from(std::env::var("CLAUDE_CONFIG_DIR").unwrap()).join("projects/x").join(format!("{}.jsonl", t.s("session")));
    std::fs::create_dir_all(file.parent().unwrap()).unwrap();
    let now = sw::clock::iso(sw::clock::now());
    let user = json!({ "type": "user", "timestamp": now, "message": { "role": "user", "content": prompt } });
    let assistant = json!({ "type": "assistant", "timestamp": now, "message": { "id": "m1", "role": "assistant", "content": [{ "type": "text", "text": "Relire le rapport de migration." }] } });
    std::fs::write(&file, format!("{user}\n{assistant}\n")).unwrap();
    b.load();
    assert!(b.text().contains("Relire le rapport de migration."));
    b.press(&["esc"]);
    assert!(b.chat(100).boxed.iter().any(|line| line.contains("Relire le rapport de migration.")), "{}", b.text());
}

#[test]
fn opening_details_requests_the_jobs_from_the_pr_on_the_task() {
    let w = world();
    let id = w.add("Check the matrix");
    patch(&id, |t| { t.put("pr", "https://github.com/o/r/pull/7"); });
    w.gh_says(json!({ "view": { "state": "OPEN", "headRefOid": "tip", "statusCheckRollup": [
        { "name": "Linux", "conclusion": "SUCCESS", "status": "COMPLETED" },
        { "name": "Mac", "conclusion": "FAILURE", "status": "COMPLETED" },
        { "context": "External checks", "state": "PENDING" }
    ] }}));
    let mut b = open(&w.root, 40);
    b.s.sel = id; b.load();
    assert!(!gh_log(&w).contains("pr view"));
    b.press(&["enter"]);
    assert!(gh_log(&w).contains("pr view 7 --json state,headRefOid,files,statusCheckRollup"));
    let screen = b.text();
    for row in ["Linux · SUCCESS", "Mac · FAILURE", "External checks · PENDING"] { assert!(screen.contains(row), "{row}: {screen}"); }
    sw::clock::advance(30_000);
    w.gh_says(json!({"noLogin":true}));
    let fx = update(&mut b.s, Event::Tick(sw::clock::now()));
    b.run(fx);
    assert!(b.text().contains("GitHub CLI"));
    assert!(!b.text().contains("Linux · SUCCESS"));
}

#[test]
fn two_fast_clicks_on_the_detail_arrow_both_scroll_at_sixty_columns() {
    use crossterm::event::{KeyModifiers, MouseButton, MouseEvent, MouseEventKind};
    use ratatui::{buffer::Buffer, layout::Rect};
    use sw::board::run::mouse::{Did, Selecting};
    let w = world();
    let id = w.add("Long task");
    patch(&id, |t| { t.put("description", "More context for this task.\n".repeat(60)); });
    let mut b = open(&w.root, 24);
    b.cols = 60;
    b.s.sel = id;
    b.load();
    b.press(&["enter"]);
    let mut mouse = Selecting::default();
    let mut point = (0, 0);
    for (at, top, redraw) in [(1000, 1, true), (1200, 2, true), (2000, 3, true), (2001, 4, false)] {
        if redraw {
            let lines = b.lines();
            let hit = b.s.key_hits.iter().find(|h| matches!(h.action, Action::Key(K::Down))).copied().unwrap();
            point = (hit.from as u16, hit.row as u16);
            let mut grid = Buffer::empty(Rect::new(0, 0, 60, 24));
            for (y, line) in lines.iter().enumerate() {
                grid.set_stringn(0, y as u16, line, 60, ratatui::style::Style::default());
            }
            mouse.capture(&grid);
        }
        let event = |kind| MouseEvent { kind, column: point.0, row: point.1, modifiers: KeyModifiers::NONE };
        assert!(matches!(mouse.on_board(&event(MouseEventKind::Down(MouseButton::Left)), at, &b.s), Did::Nothing));
        let Did::Event(click) = mouse.on_board(&event(MouseEventKind::Up(MouseButton::Left)), at + 1, &b.s) else { panic!("the arrow should receive each click") };
        update(&mut b.s, click);
        assert_eq!(b.s.panel_top, top);
    }
}
