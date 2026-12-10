//! Clicking task rows and running task actions with no keyboard shortcuts.
use super::buttons::{button, click_row};
use crate::common;
use common::{board::open, *};
use serde_json::json;
use sw::board::{job::Job, keys::K, update::{list::relist, update, Effect, Event}};
use sw::json::Js;

#[test]
fn a_second_click_opens_the_full_task_and_a_first_click_only_selects_it() {
    let w = world();
    let id = w.add("Fix the login");
    let mut s = open(&w.root, 30);
    s.s.side = false;
    s.s.sel = sw::board::update::top::top_id(&s.s);
    s.load();
    click_row(&mut s, &id);
    assert!(!s.s.full && s.s.sel == id);
    click_row(&mut s, &id);
    assert!(s.s.full && s.s.sel == id);
    s.press(&["esc"]);
    let fx = button(&mut s, K::Panel);
    s.run(fx);
    assert!(s.s.full);
}

#[test]
fn a_double_click_opens_the_selected_detail_even_if_the_list_moves_between_clicks() {
    use crossterm::event::{KeyModifiers, MouseButton, MouseEvent, MouseEventKind};
    use sw::board::run::mouse::{Did, Selecting};
    let w = world();
    w.script(json!({ "worker": [{ "status": "working" }] }));
    let id = w.add("Fix the login");
    delegate(&id); settle(&id);
    let mut s = open(&w.root, 40);
    s.s.side = false;
    s.s.sel = sw::board::update::top::top_id(&s.s);
    s.load();
    s.lines();
    let row = s.s.list_ids.iter().position(|x| x == &id).unwrap();
    let x = 8;
    let y = (s.s.list_at.unwrap().0 + row) as u16;
    let mut mouse = Selecting::default();
    let ev = |kind| MouseEvent { kind, column: x, row: y, modifiers: KeyModifiers::NONE };
    let down = ev(MouseEventKind::Down(MouseButton::Left));
    let up = ev(MouseEventKind::Up(MouseButton::Left));
    assert!(matches!(mouse.mouse(&down, 1000, Some((&id, false)), false), Did::Nothing));
    let Did::Event(first) = mouse.mouse(&up, 1010, Some((&id, false)), false) else { panic!("the first click must select") };
    assert!(update(&mut s.s, first).iter().all(|e| !matches!(e, Effect::Run(_))));
    assert_eq!(s.s.sel, id);
    // After reflow the same screen cell can belong to a different row.
    assert!(matches!(mouse.mouse(&down, 1200, None, false), Did::Nothing));
    let Did::Event(second) = mouse.mouse(&up, 1210, None, false) else { panic!("the second click must open") };
    let fx = update(&mut s.s, second);
    assert!(s.s.full, "{fx:?}");
    assert!(fx.iter().all(|e| !matches!(e, Effect::Run(Job::OpenAgent { .. }))));
    let fx = button(&mut s, K::Open);
    assert!(fx.iter().any(|e| matches!(e, Effect::Run(Job::OpenAgent { id: target, .. }) if target == &id)), "{fx:?}");
    unsafe { std::env::set_var("HERDR_ENV", "1") };
    s.run(fx);
    let pane = task(&id).at("link").t("pane");
    assert!(calls(&w).iter().any(|cmd| cmd == &format!("pane zoom {pane} --on")));

    // An already selected row opens on the first click and does not open again on the second.
    mouse = Selecting::default();
    mouse.mouse(&down, 2000, Some((&id, true)), false);
    assert!(matches!(mouse.mouse(&up, 2010, Some((&id, true)), false), Did::Event(Event::Click { .. })));
    mouse.mouse(&down, 2300, Some((&id, true)), false);
    assert!(matches!(mouse.mouse(&up, 2310, Some((&id, true)), false), Did::Nothing));

    // A press and release at different cells cannot act on the release cell.
    mouse.mouse(&down, 3000, Some((&id, true)), false);
    let moved = MouseEvent { column: x + 1, ..up };
    assert!(matches!(mouse.mouse(&moved, 3010, Some((&id, true)), false), Did::Nothing));
}

#[test]
fn start_and_approve_buttons_work_with_their_shortcuts_unset() {
    use sw::store::settings::{change::set_value, lookup::Scope};
    let w = world();
    set_value("board.keys", &json!("delegate=none,yes=none,panel=none"), &Scope::you()).unwrap();
    let id = w.add("Fix the login");
    let mut s = open(&w.root, 30);
    s.s.side = false;
    s.s.sel = id.clone();
    s.load();
    let fx = button(&mut s, K::Delegate);
    assert!(fx.iter().any(|e| matches!(e, Effect::Run(Job::Delegate { id: target, .. }) if target == &id)), "{fx:?}");
    let fx = button(&mut s, K::Panel);
    assert!(fx.is_empty() && s.s.full);
    s.press(&["esc"]);
    let mut row = (**s.s.items.iter().find(|r| r.s("id") == id).unwrap()).clone();
    row.insert("stage".into(), json!("approval"));
    row.insert("state".into(), json!("blocked"));
    s.s.data.items = vec![std::sync::Arc::new(row)];
    relist(&mut s.s);
    let fx = button(&mut s, K::Yes);
    assert!(fx.iter().all(|e| !matches!(e, Effect::Run(_))), "{fx:?}");
    assert!(matches!(&s.s.ask.as_ref().unwrap().yes, Job::Approve { id: target, .. } if target == &id));
}


#[test]
fn approval_stays_visible_and_clickable_at_sixty_columns() {
    let w = world_with(Opts { repo: true, settings: json!({ "board.machines": "vm-a" }), ..Default::default() });
    let mut s = open(&w.root, 30);
    s.s.side = false;
    s.cols = 60;
    update(&mut s.s, Event::Machines(sw::remote::machines()));
    update(&mut s.s, Event::Remote { label: "vm-a".into(), answer: Ok(json!({ "tasks": [
        { "id": "proj/1", "title": "Ready on VM", "stage": "approval", "state": "blocked", "agent": "claude", "link": { "pane": "w1:p1" } }
    ] })) });
    s.press(&["alt+m"]);
    s.s.sel = "vm-a:proj/1".into();
    relist(&mut s.s);
    let fx = button(&mut s, K::Yes);
    assert!(fx.iter().all(|e| !matches!(e, Effect::Run(_))));
    assert!(matches!(&s.s.ask.as_ref().unwrap().yes, Job::Far { host, action, .. } if host == "vm-a" && action == "approve"));
}

#[test]
fn detail_opens_on_enter_and_answers_the_selected_task() {
    let w = world();
    let id = w.add("Explain the migration");
    let mut b = open(&w.root, 30);
    b.s.sel = id.clone(); b.load();
    let fx = b.hold("enter");
    assert!(b.s.full && b.s.reply && b.s.reply_id == id, "{fx:?}");
    b.typed("C'est quoi ce ticket ?");
    let fx = b.hold("enter");
    assert!(fx.iter().any(|e| matches!(e, Effect::Run(Job::Tell { id: to, text, .. }) if to == &id && text == "C'est quoi ce ticket ?")), "{fx:?}");
}
