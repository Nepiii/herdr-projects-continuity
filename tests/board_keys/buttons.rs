//! The buttons on the text box's bottom edge: for the selected row only the keys that act on it, each with its key
//! beside it, and a click that presses that key. The way to another machine's project coordinator by the mouse alone
//! is buttons_vm.rs.
use crate::common;
use common::board::{open, Board};
use common::fixtures::fixture_rows;
use common::*;
use serde_json::json;
use sw::board::data::Data;
use sw::board::job::Job;
use sw::board::keys::K;
use sw::board::state::{Ctx, State};
use sw::board::update::buttons::of;
use sw::board::update::heads::{group_id, HEAD};
use sw::board::update::{list::relist, update, Effect, Event};
use sw::json::Js;

pub fn coord_world(machines: &str) -> World {
    let w = world_with(Opts { repo: true, settings: json!({ "coordinator.agent": "claude", "review.when": "never", "board.machines": machines }), ..Default::default() });
    let home = w.base.join("home-coord");
    std::fs::create_dir_all(&home).unwrap();
    unsafe { std::env::set_var("HERDR_PROJECTS_COORDINATOR_DIR", &home) };
    w
}
/// This machine and the VM, which knows the project expeditions-board and has started no coordinator.
pub fn with_vm() -> (World, Board) {
    let w = coord_world("vm");
    w.add("Fix the login");
    let mut s = open(&w.root, 40); s.s.side = false;
    update(&mut s.s, Event::Machines(sw::remote::machines()));
    let answer = json!({ "host": "vm", "version": "9.0.0", "coordinator": { "state": "none" }, "coordinators": {}, "projects": ["expeditions-board"], "tasks": [] });
    update(&mut s.s, Event::Remote { label: "vm".into(), answer: Ok(answer) });
    for _ in 0..4 { if s.s.scope == "*" { break; } s.press(&["alt+m"]); }
    assert_eq!(s.s.scope, "*");
    (w, s)
}
pub fn vm_project() -> String { format!("{HEAD}repo\tvm\texpeditions-board") }
/// A click at a cell of the screen as it is drawn now; what it started is not run.
pub fn click_at(s: &mut Board, x: usize, y: usize) -> Vec<Effect> { s.lines(); update(&mut s.s, Event::Click { x: x as u16, y: y as u16 }) }
/// A click on the button of the key `k`, which must be there.
pub fn button(s: &mut Board, k: K) -> Vec<Effect> {
    s.lines();
    let h = s.s.bar_hits.iter().find(|h| h.3 == k).copied().unwrap_or_else(|| panic!("no button for {k:?}: {}", s.text()));
    click_at(s, h.1, h.0)
}
/// A click on a row of the list, on its name (not its caret).
pub fn click_row(s: &mut Board, id: &str) {
    s.lines();
    let at = s.s.list_ids.iter().position(|x| x == id).unwrap_or_else(|| panic!("{id} is not in view: {}", s.text()));
    let x = s.s.list_carets[at].map(|c| c + 3).unwrap_or(8);
    let fx = click_at(s, x, s.s.list_at.unwrap().0 + at);
    s.run(fx); s.load();
}

#[test]
fn on_this_machine_a_message_by_talk_starts_the_projects_coordinator_and_open_and_stop_are_its() {
    let w = coord_world("none");
    w.add("Fix the login");
    w.script(json!({ "coordinator": [{ "said": "Proj has one task open." }] }));
    let mut s = open(&w.root, 40); s.s.side = false;
    s.press(&["tab"]); assert_eq!(s.s.show, 1);
    let proj = format!("{HEAD}repo\t\tproj");
    assert!(s.text().contains("○ ▾ proj"), "never started, listed: {}", s.text());
    click_row(&mut s, &proj); assert_eq!(s.s.sel, proj);
    assert!(s.s.reply && s.s.reply_id == proj, "the click points the chat at its coordinator");
    s.typed("what is open here?"); s.press(&["enter"]);
    flush(); sw::runner::drain_jobs(&|job, id, extra| { sw::jobs::run_job(job, id, extra); flush(); }); s.load();
    let prompts: Vec<String> = w.state().arr("panes").iter().find(|p| p.at("agent").s("name") == "sw-coordinator-proj").map(|p| p.at("agent").arr("prompts").iter().map(sw::json::text).collect()).unwrap_or_default();
    assert_eq!(prompts, vec!["what is open here?"], "its coordinator started with the message");
    let co = sw::coordinator::co::Co::project(&w.socket, "proj");
    assert!(sw::board::update::shows::running(&s.s, &proj), "it runs, and is counted");
    // Open agent: its pane is put in front; Stop: it stops, and is counted no more
    let fx = button(&mut s, K::Open); assert!(fx.iter().any(|e| matches!(e, Effect::Run(Job::CoordOpen { to, .. }) if to == "project:proj")), "{fx:?}");
    // outside a herdr window the board's terminal becomes its pane's until you detach (as alt+o does), then is the board again
    let mut went = vec![];
    let mut fx = fx;
    while let Some(e) = fx.pop() { match e { Effect::Run(j) => { let d = sw::board::job::run(j); fx.extend(update(&mut s.s, Event::Done(d))); } Effect::Attach { args, .. } => went.push(args.join(" ")), _ => {} } }
    let look = sw::coordinator::look::look(co.clone());
    assert!(!look.pane.is_empty() && went.len() == 1 && went[0].contains(&look.pane), "went into its pane: {went:?} {}", look.pane);
    s.load(); assert!(!s.closed && s.s.sel == proj, "back on the board");
    let fx = button(&mut s, K::Stop); assert!(fx.iter().any(|e| matches!(e, Effect::Run(Job::CoordRun { to, on: false, .. }) if to == "project:proj")), "{fx:?}");
    s.run(fx); flush(); sw::runner::drain_jobs(&|job, id, extra| { sw::jobs::run_job(job, id, extra); flush(); }); s.load();
    assert!(!sw::board::update::shows::running(&s.s, &proj), "stopped: {:?}", sw::coordinator::look::look(co).state);
}

/// Which buttons each kind of row has: only the keys that act on it.
#[test]
fn each_row_has_only_the_buttons_that_act_on_it() {
    let w = world();
    let id = w.add("Max length for task titles");
    let now = sw::clock::now();
    let rows = fixture_rows(&task(&id), now);
    let items = rows.iter().map(|(_, r)| {
        let mut row = r.clone();
        if row.s("id") == "proj/5" { row.insert("link".into(), json!({ "pane": "w1:p1" })); }
        std::sync::Arc::new(row)
    }).collect();
    let data = Data { items, loaded: true, session: "default".into(), repo: "proj".into(), repo_root: w.root_str(), ..Default::default() };
    let mut s = State::new(Ctx { cwd: w.root_str(), ..Default::default() }, data);
    let at = |s: &mut State, sel: &str| { s.sel = sel.into(); relist(s); of(s).into_iter().map(|(k, _)| k).collect::<Vec<K>>() };
    // a task with an agent at work; one to do with none (put an agent on it); one ready to approve; one archived
    assert_eq!(at(&mut s, "proj/5"), vec![K::Talk, K::Panel, K::Open, K::Stop, K::Archive, K::Settings]);
    assert_eq!(at(&mut s, "proj/1"), vec![K::Talk, K::Panel, K::Delegate, K::Stop, K::Archive, K::Settings]);
    assert!(at(&mut s, "proj/11").contains(&K::Yes), "approve, where the hint line offers it");
    assert!(!at(&mut s, "proj/5").contains(&K::Yes));
    s.archive_view = true; relist(&mut s);
    // archived: its stop key would remove it for good, which a button called Stop does not say
    assert_eq!(at(&mut s, "proj/16"), vec![K::Panel, K::Archive, K::Settings]);
    s.archive_view = false; relist(&mut s);
    // a status group's heading has no agent: no button
    let todo = group_id(&s, "", "to do");
    assert_eq!(at(&mut s, &todo), vec![]);
    // with words typed, a question up or the menu open: none
    s.sel = "proj/5".into(); relist(&mut s);
    s.input.set_text("half"); assert!(of(&s).is_empty()); s.input.set_text("");
    s.menu = Some(Default::default()); assert!(of(&s).is_empty()); s.menu = None;
    assert!(!of(&s).is_empty());
}

#[test]
fn a_button_is_its_web_word_with_its_key_and_does_nothing_while_words_are_typed() {
    let w = world();
    let id = w.add("Fix the login");
    let mut s = open(&w.root, 30); s.s.side = false;
    s.s.sel = id.clone(); s.load();
    let edge = s.lines().into_iter().rev().nth(1).unwrap();
    assert!(edge.starts_with("── Talk space ─ Full task enter ─ Start agent ctrl+s ─ Stop ctrl+x ─"), "{edge}");
    // typing: the edge is the box's plain edge again, and a click where Talk stood selects nothing and presses nothing
    let h = s.s.bar_hits[0];
    s.typed("half a thought");
    let edge = s.lines().into_iter().rev().nth(1).unwrap();
    assert!(edge.chars().all(|c| c == '─'), "{edge}");
    let fx = click_at(&mut s, h.1, h.0);
    assert!(fx.is_empty() && s.s.value() == "half a thought" && !s.s.reply, "{fx:?}");
    // Stop on a task asks first, as its key does
    s.press(&["esc"]);
    let fx = button(&mut s, K::Stop); s.run(fx);
    assert!(s.s.ask.is_some() || s.s.items.iter().all(|r| r.s("id") != id), "{}", s.text());
}

#[test]
fn a_click_on_a_projects_caret_folds_it_and_on_its_name_selects_it() {
    let (_w, mut s) = with_vm();
    s.press(&["tab"]);
    let row = sw::board::update::heads::machine_id("vm");
    s.lines();
    let at = s.s.list_ids.iter().position(|x| *x == row).unwrap();
    let (x, y) = (s.s.list_carets[at].unwrap(), s.s.list_at.unwrap().0 + at);
    let fx = click_at(&mut s, x, y); s.run(fx);
    assert!(s.s.folded.contains(&row) && s.text().contains("▸ vm  1 project coordinator"), "{}", s.text());
    let fx = click_at(&mut s, x, y); s.run(fx);
    assert!(!s.s.folded.contains(&row));
    click_row(&mut s, &row);
    assert_eq!(s.s.sel, row); assert!(!s.s.folded.contains(&row));
    // the top row: its coordinator is the one the chat talks to already, so Talk would change nothing there
    let top = sw::board::update::top::all_id();
    click_row(&mut s, &top);
    let keys: Vec<K> = of(&s.s).into_iter().map(|(k, _)| k).collect();
    assert_eq!(s.s.sel, top); assert!(keys.contains(&K::Open) && !keys.contains(&K::Talk), "{keys:?}");
}

/// The frames of that way, kept in tests/frames/coordinators-vm.txt: a click on the VM's project under Coordinators,
/// its buttons and the chat talking to its coordinator; then Talk, back to the top row's.
#[test]
fn a_frame_of_the_way_to_the_vms_project_coordinator() {
    let (_w, mut s) = with_vm();
    s.rows = 20;
    s.press(&["tab"]); click_row(&mut s, &vm_project());
    let host = sw::shown::words::clean(&sw::remote::check::hostname());
    let frame = |s: &mut Board| s.screen(100).iter().map(|l| l.replace(&host, "HOST")).collect::<Vec<_>>().join("\n");
    let selected = frame(&mut s);
    let fx = button(&mut s, K::Talk); s.run(fx);
    let got = format!("== a click on its row: the chat talks to its coordinator\n{selected}\n== Talk: back to the top row's\n{}\n", frame(&mut s));
    let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/frames/coordinators-vm.txt");
    let want = std::fs::read_to_string(&path).unwrap_or_default();
    if want.is_empty() || std::env::var("UPDATE_FRAMES").is_ok() { std::fs::write(&path, &got).unwrap(); return; }
    assert_eq!(got, want, "the frame changed: UPDATE_FRAMES=1 npm run check board-keys writes it again");
}

/// A window too narrow for every button says how many are left out (the ? menu has them all), and never cuts one.
#[test]
fn a_narrow_edge_says_how_many_buttons_it_leaves_out() {
    let w = world();
    let id = w.add("Fix the login");
    let mut s = open(&w.root, 30); s.s.side = false;
    s.s.sel = id; s.load();
    let all = of(&s.s).len();
    for cols in [40, 60, 80] {
        let edge = s.screen(cols).into_iter().rev().nth(1).unwrap();
        let shown = s.s.bar_hits.iter().filter(|h| h.3 != K::Menu).count();
        assert!(shown < all && edge.contains(&format!(" +{} ", all - shown)), "{cols}: {edge}");
        assert_eq!(sw::text::width(&edge), cols);
    }
    let edge = s.screen(160).into_iter().rev().nth(1).unwrap();
    assert!(s.s.bar_hits.len() == all && !edge.contains(" +"), "{edge}");
}

/// A machine on an older version sends no list of its projects: those its tasks are in are listed under Coordinators.
#[test]
fn an_older_machines_projects_are_those_its_tasks_are_in() {
    let w = coord_world("vm");
    w.add("Fix the login");
    let mut s = open(&w.root, 40); s.s.side = false;
    update(&mut s.s, Event::Machines(sw::remote::machines()));
    let answer = json!({ "host": "vm", "version": "9.0.0", "coordinator": { "state": "none" }, "coordinators": {}, "tasks": [{ "id": "old-proj/1", "title": "Far away", "state": "idle", "stage": "todo", "at": 1, "created": 1 }] });
    update(&mut s.s, Event::Remote { label: "vm".into(), answer: Ok(answer) });
    for _ in 0..4 { if s.s.scope == "*" { break; } s.press(&["alt+m"]); }
    s.press(&["tab"]); assert_eq!(s.s.show, 1);
    assert!(s.text().contains("○ ▾ old-proj"), "{}", s.text());
}
