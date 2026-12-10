//! The way to another machine's project coordinator, by the mouse alone and by the keys, unchanged: the Coordinators
//! filter, its row (the chat then talks to its coordinator), Talk, a message that starts it there, Open agent, back on
//! the board, Stop. The VM is reached through the ssh stand-in, and what the board asks it is done by its own door.
use super::buttons::{button, click_at, click_row, coord_world, vm_project};
use crate::common;
use common::board::{open, Board};
use common::*;
use serde_json::{json, Value};
use sw::board::keys::K;
use sw::board::update::{list::relist, update, Event};
use sw::json::Js;

/// This machine, and the VM through the ssh stand-in: what the board asks the VM is then done by the VM's own door, in
/// this test (the same world plays both), and what the VM lists comes back to the board as its answer.
fn vm_for_real() -> (World, crate::far::Far, Board) {
    let w = coord_world("vm");
    let far = crate::far::Far::new(&w.base);
    w.add("Fix the login");
    let parc = w.base.join("expeditions-board");
    std::fs::create_dir_all(&parc).unwrap();
    git(&parc, &["init", "-q", "-b", "main"]);
    sw::actions::filing::add(&parc, "Renew the certificates", Default::default()).unwrap();
    let mut s = open(&w.root, 40); s.s.side = false;
    update(&mut s.s, Event::Machines(sw::remote::machines()));
    vm_lists(&mut s);
    for _ in 0..4 { if s.s.scope == "*" { break; } s.press(&["alt+m"]); }
    assert_eq!(s.s.scope, "*");
    (w, far, s)
}
/// The VM's list, as its door sends it, read by the board.
fn vm_lists(s: &mut Board) {
    let mut j = sw::remote::remote_list(); j["host"] = json!("vm");
    update(&mut s.s, Event::Remote { label: "vm".into(), answer: Ok(j) }); relist(&mut s.s);
}
/// What the board last asked the VM (`what`: dispatch or do), done there by its door.
fn vm_does(far: &crate::far::Far, what: &str) -> (Value, Value) {
    let (who, asked, req) = far.asked().pop().unwrap_or_else(|| panic!("the VM was asked nothing"));
    assert_eq!((who.as_str(), asked.as_str()), ("vm", what), "{req}");
    let out = sw::remote::door(what, &req).unwrap_or_else(|e| panic!("the VM's door: {}", e.msg));
    flush(); sw::runner::drain_jobs(&|job, id, extra| { sw::jobs::run_job(job, id, extra); flush(); });
    (req, out)
}
/// What a key or a click started, run: the jobs, and where this terminal was attached (`Attach`, which a terminal board
/// hands over to until you detach).
fn attached(s: &mut Board, mut fx: Vec<sw::board::update::Effect>) -> Vec<String> {
    use sw::board::update::Effect;
    let mut went = vec![];
    while let Some(e) = fx.pop() { match e { Effect::Run(j) => { let d = sw::board::job::run(j); fx.extend(update(&mut s.s, Event::Done(d))); } Effect::Attach { command, args, .. } => went.push(format!("{command} {}", args.join(" "))), _ => {} } }
    went
}
fn vm_coord(s: &Board) -> String { s.s.remotes.get("vm").map(|m| m.coords.at("project:expeditions-board").t("state")).unwrap_or_default() }
/// The way, by the mouse (`mouse`) or by the keys: the Coordinators filter, the VM's project, a message that starts its
/// coordinator there, going into it, back on the board, stopping it.
fn the_way(mouse: bool) {
    let (w, far, mut s) = vm_for_real();
    if mouse {
        s.lines();
        let f = s.s.show_hits.iter().find(|h| h.3 == sw::board::update::shows::COORDS).copied().unwrap();
        let fx = click_at(&mut s, f.1, f.0); s.run(fx);
    } else { s.press(&["tab"]); }
    assert_eq!(s.s.show, 1);
    let t = s.text();
    assert!(t.contains("▾ vm") && t.contains("○ ▾ expeditions-board") && !t.contains("Nothing here yet"), "never started, listed: {t}");
    // its row: selected, and the chat points at its coordinator, as space does
    if mouse {
        click_row(&mut s, &vm_project());
        assert!(!s.s.folded.contains(&vm_project()), "a click on its name does not fold it");
    } else {
        for _ in 0..12 { if s.s.sel == vm_project() { break; } s.press(&["down"]); }
        s.press(&["space"]);
    }
    assert_eq!(s.s.sel, vm_project());
    assert!(s.s.reply && s.s.reply_id == vm_project(), "the chat talks to its coordinator");
    assert!(s.text().contains("expeditions-board  · Project coordinator"), "{}", s.text());
    if mouse {
        // Talk, as space: back to the top row's coordinator, and to this one again
        let fx = button(&mut s, K::Talk); s.run(fx); assert!(!s.s.reply);
        let fx = button(&mut s, K::Talk); s.run(fx); assert!(s.s.reply && s.s.reply_id == vm_project());
    }
    // a message: sent to the VM, whose door starts its project coordinator with it
    far.answers("vm", "dispatch", &json!({ "ok": true, "msg": "sent" }));
    s.typed("how is the fleet?"); s.press(&["enter"]);
    let (req, _) = vm_does(&far, "dispatch");
    assert_eq!((req.t("text"), req.t("to")), ("how is the fleet?".to_string(), "project:expeditions-board".to_string()));
    let pane = w.state().arr("panes").iter().find(|p| p.at("agent").s("name").starts_with("sw-coordinator-expeditions")).cloned().unwrap_or_else(|| panic!("no coordinator started: {}", w.state()));
    assert_eq!(pane.at("agent").arr("prompts").iter().map(sw::json::text).collect::<Vec<_>>(), vec!["how is the fleet?"]);
    vm_lists(&mut s);
    assert!(["idle", "working", "starting"].contains(&vm_coord(&s).as_str()), "the VM says it runs: {}", vm_coord(&s));
    // Open agent, outside a herdr window: the VM's door finds its pane and answers it (its answer is what the stand-in
    // sends back), and this terminal attaches to that pane there, over ssh, until you detach; then the board is back
    s.s.ctx.in_herdr = false;
    let open_req = |focus: bool| json!({ "id": "", "to": "project:expeditions-board", "focus": focus, "action": "coordinator-open", "by": "you" });
    let there = sw::remote::door("do", &open_req(false)).unwrap();
    assert!(there.b("ok") && there.s("pane") == pane.s("pane_id") && !there.b("focused"), "{there}");
    far.answers("vm", "do", &there);
    let fx = if mouse { button(&mut s, K::Open) } else { s.hold("alt+o") };
    let went = attached(&mut s, fx);
    let (_, asked, req) = far.asked().pop().unwrap();
    assert_eq!((asked.as_str(), req.clone()), ("do", open_req(false)), "the board asked the VM what its door answered");
    assert!(went.len() == 1 && went[0].contains("vm") && went[0].contains(&format!("agent attach {}", pane.s("pane_id"))), "attached to its pane there: {went:?}");
    s.load();
    assert!(!s.closed && s.s.sel == vm_project() && s.text().contains("▾ expeditions-board"), "back on the board: {}", s.text());
    // in a herdr window: the VM's herdr puts its pane in front, and this terminal stays the board's
    s.s.ctx.in_herdr = true;
    let there = sw::remote::door("do", &open_req(true)).unwrap();
    assert!(there.b("focused") && w.state().arr("focus").iter().any(|f| f.to_string().contains(pane.s("pane_id"))), "in front there: {there} {:?}", w.state().at("focus"));
    far.answers("vm", "do", &there);
    let fx = if mouse { button(&mut s, K::Open) } else { s.hold("alt+o") };
    assert!(attached(&mut s, fx).is_empty() && far.asked().pop().unwrap().2 == open_req(true), "no attach: it is in front there");
    s.s.ctx.in_herdr = false;
    // Stop: the VM's door stops it, and its row says so again
    far.answers("vm", "do", &json!({ "ok": true, "msg": "Stopped." }));
    if mouse { let fx = button(&mut s, K::Stop); s.run(fx); } else { s.press(&["ctrl+x"]); }
    let (req, _) = vm_does(&far, "do");
    assert_eq!((req.s("action"), req.s("to")), ("coordinator-stop", "project:expeditions-board"));
    vm_lists(&mut s);
    assert!(!["idle", "working", "starting", "blocked"].contains(&vm_coord(&s).as_str()), "stopped there: {}", vm_coord(&s));
    assert!(!sw::board::update::shows::running(&s.s, &vm_project()), "no longer counted");
}

#[test]
fn by_the_mouse_alone_to_another_machines_project_coordinator_talk_open_and_stop() { the_way(true); }

#[test]
fn the_same_way_by_the_keys_is_unchanged() { the_way(false); }

/// A machine that sends an empty list of projects knows none: a task's repo whose folder is gone there is no row.
#[test]
fn an_empty_list_of_projects_is_taken_as_it_is() {
    let w = coord_world("vm");
    w.add("Fix the login");
    let mut s = open(&w.root, 40); s.s.side = false;
    update(&mut s.s, Event::Machines(sw::remote::machines()));
    let answer = json!({ "host": "vm", "version": "9.0.0", "coordinator": { "state": "none" }, "coordinators": {}, "projects": [], "tasks": [{ "id": "missing-folder/1", "title": "Far", "state": "idle", "stage": "todo", "at": 1, "created": 1 }] });
    update(&mut s.s, Event::Remote { label: "vm".into(), answer: Ok(answer) });
    for _ in 0..4 { if s.s.scope == "*" { break; } s.press(&["alt+m"]); }
    s.press(&["tab"]);
    assert!(s.text().contains("▾ vm") && !s.text().contains("missing-folder"), "{}", s.text());
}

