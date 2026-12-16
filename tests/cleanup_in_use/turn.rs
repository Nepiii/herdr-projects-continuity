//! A turn of its agent that starts while a merged task is cleaned up, at whatever call to herdr, before its space is
//! closed, keeps the space open (tried again on the next pass), its worktree unsaved or not: the last look before the
//! close sees it.
use crate::common;
use common::*;
use serde_json::json;
use std::cell::Cell;
use std::path::Path;
use std::process::{Command, Stdio};
use std::rc::Rc;
use sw::herdr::cli::{Fake, Ran};
use sw::json::*;

/// The world's fake herdr, counting its calls once `id` is done: at call `at` (or, `on_list`, at its `at`th `pane list`
/// once the worktree is dirty) the agent of `pane` starts a turn. `close` is the call that closed `ws`, if any.
struct Turn { f: Rc<herdr::FakeHerdr>, id: String, pane: String, ws: String, wt: String, at: i64, on_list: bool, n: Cell<i64>, lists: Cell<i64>, close: Cell<i64>, fired: Cell<bool>, fired_at: Cell<i64> }
impl Turn {
    fn start(&self) {
        let mut st = self.f.st.borrow_mut();
        let seq = st.i("seq") + 1;
        st["seq"] = json!(seq);
        for p in st["panes"].as_array_mut().unwrap() { if p.s("pane_id") == self.pane && p.at("agent").is_object() { p["agent"]["status"] = json!("working"); p["agent"]["seq"] = json!(seq); } }
        self.fired.set(true);
    }
}
impl Fake for Turn {
    fn run(&self, a: &[String], input: &str) -> Ran {
        if sw::store::tasks::get(&self.id).map(|t| t.s("stage") == "done").unwrap_or(false) {
            let n = self.n.get();
            self.n.set(n + 1);
            let list = a.len() > 1 && a[0] == "pane" && a[1] == "list" && Path::new(&self.wt).join("unsaved.txt").exists();
            if list { self.lists.set(self.lists.get() + 1); }
            if !self.fired.get() && ((!self.on_list && n == self.at) || (self.on_list && list && self.lists.get() - 1 == self.at)) { self.fired_at.set(n); self.start(); }
            let closes = (a.len() > 2 && a[0] == "workspace" && a[1] == "close" && a[2] == self.ws) || (a.len() > 1 && a[0] == "worktree" && a[1] == "remove" && a.contains(&self.ws));
            if closes && self.close.get() < 0 { self.close.set(n); }
        }
        self.f.run(a, input)
    }
    fn kids(&self, pid: i64) -> Vec<i64> { self.f.kids(pid) }
    fn wired_to(&self, pid: i64, group: &[i64]) -> Option<bool> { self.f.wired_to(pid, group) }
    fn wiring(&self, pid: i64, group: &[i64]) -> sw::herdr::procs::Wiring { self.f.wiring(pid, group) }
    fn command(&self, pid: i64) -> Option<String> { self.f.command(pid) }
    fn parent(&self, pid: i64) -> Option<i64> { self.f.parent(pid) }
    fn streams(&self, pid: i64, group: &[i64]) -> Option<sw::herdr::quiet_helper::Streams> { self.f.streams(pid, group) }
    fn kill(&self, pid: i64) { self.f.kill(pid) }
    fn alive(&self, pid: i64) -> Option<bool> { self.f.alive(pid) }
    fn found(&self) -> bool { self.f.found() }
}
fn open(w: &World, ws: &str) -> bool { w.state().arr("workspaces").iter().any(|x| x.s("workspace_id") == ws) }

/// A task merged with a turn starting at call `at` of its clean-up (or at its last pane lists, `on_list`): whether the
/// turn started, the call it started at, the call that closed its space (-1: none), whether its space is open, and the task.
fn run(w: &World, n: &str, at: i64, on_list: bool) -> (bool, i64, i64, bool, Obj) {
    w.script(json!({ "worker": [{ "files": { format!("{n}.txt"): "x\n" }, "commit": n, "note": "Did it." }] }));
    let id = w.add(&format!("Task {n}"));
    delegate(&id);
    let t = settle(&id);
    assert_eq!(t.s("stage"), "approval", "{}", t.at("failure"));
    let mut server = Command::new("sleep").arg("60").current_dir(t.s("worktree")).stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::null()).spawn().unwrap(); // what runs from it is looked at
    let f = Rc::new(Turn { f: w.fake.clone(), id: id.clone(), pane: t.at("link").t("pane"), ws: t.at("link").t("workspace"), wt: t.t("worktree"), at, on_list, n: Cell::new(0), lists: Cell::new(0), close: Cell::new(-1), fired: Cell::new(false), fired_at: Cell::new(-1) });
    sw::herdr::cli::set_fake(Some(f.clone()));
    sw::actions::finish_line::approve(&id, None, false).unwrap();
    let c = settle(&id);
    sw::herdr::cli::set_fake(Some(w.fake.clone()));
    let _ = server.kill(); let _ = server.wait();
    assert_eq!(c.s("stage"), "done", "{}", c.at("failure"));
    (f.fired.get(), f.fired_at.get(), f.close.get(), open(w, t.at("link").s("workspace")), c)
}

#[test]
fn a_turn_reported_working_by_the_last_pane_check_keeps_the_dirty_workspace_open() {
    // its teardown leaves an unsaved file: the clean-up keeps the worktree, and the last pane list starts a turn
    let w = world_with(Opts { repo: true, settings: json!({ "review.when": "never", "workspace.teardown": "echo x > unsaved.txt" }), ..Default::default() });
    // each pane list after the worktree went dirty in turn, the last one included
    for k in 0.. {
        let (fired, at, close, open, c) = run(&w, &format!("list-{k}"), k, true);
        if !fired { assert!(k > 0, "a pane list came after the worktree went dirty"); break; }
        if close < 0 || at < close { assert!(open && c.b("tidy"), "turn at pane list {k} (call {at}, closed at {close}): its space stays open: {:?} {}", c.at("kept"), c.s("msg")); }
        assert!(k < 50, "the clean-up never ends");
    }
}

#[test]
fn a_turn_started_at_any_call_of_the_clean_up_before_its_space_closes_keeps_it_open() {
    for dirty in [true, false] {
        let settings = if dirty { json!({ "review.when": "never", "workspace.teardown": "echo x > unsaved.txt" }) } else { json!({ "review.when": "never" }) };
        let w = world_with(Opts { repo: true, settings, ..Default::default() });
        for at in 0.. {
            let (fired, _, close, open, c) = run(&w, &format!("d{dirty}-{at}"), at, false);
            if !fired { break; } // past its last call
            // a turn that starts as herdr closes the space cannot be seen
            if close < 0 || at < close { assert!(open && c.b("tidy"), "dirty {dirty}, turn at call {at}, closed at {close}: {:?} {}", c.at("kept"), c.s("msg")); }
            assert!(at < 400, "the clean-up never ends");
        }
    }
}
