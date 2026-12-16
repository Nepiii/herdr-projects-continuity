//! A worktree kept for its unsaved files: the look at what runs from it comes before the last look at its agent, so a
//! turn started meanwhile keeps its space open; and what its agent launched that outlives the space is named on its
//! line wherever it now runs.
use crate::common;
use common::*;
use serde_json::{json, Value};
use std::path::Path;
use std::process::{Command, Stdio};
use std::rc::Rc;
use sw::herdr::cli::{Fake, Ran};
use sw::json::*;

/// The world's fake herdr, with two more turns: `turnOnScan` (its agent starts a turn as soon as herdr is asked what
/// runs in its pane, once the worktree is dirty) and `launched` (a real process the agent's terminal holds, pid 1's child).
struct Scan(Rc<herdr::FakeHerdr>, String);
impl Fake for Scan {
    fn run(&self, a: &[String], input: &str) -> Ran {
        if a.iter().any(|x| x == "process-info") && self.0.st.borrow().b("turnOnScan") && Path::new(&self.1).join("unsaved.txt").exists() {
            let mut st = self.0.st.borrow_mut();
            let seq = st.i("seq") + 1;
            st["seq"] = json!(seq);
            for p in st["panes"].as_array_mut().unwrap() { if p.at("agent").is_object() { p["agent"]["status"] = json!("working"); p["agent"]["seq"] = json!(seq); } }
        }
        self.0.run(a, input)
    }
    fn kids(&self, pid: i64) -> Vec<i64> { let l = self.0.st.borrow().i("launched"); if pid == 1 && l > 0 { vec![l] } else { self.0.kids(pid) } }
    fn wired_to(&self, pid: i64, group: &[i64]) -> Option<bool> { self.0.wired_to(pid, group) }
    fn wiring(&self, pid: i64, group: &[i64]) -> sw::herdr::procs::Wiring { self.0.wiring(pid, group) }
    fn command(&self, pid: i64) -> Option<String> { self.0.command(pid) }
    fn parent(&self, pid: i64) -> Option<i64> { self.0.parent(pid) }
    fn streams(&self, pid: i64, group: &[i64]) -> Option<sw::herdr::quiet_helper::Streams> { self.0.streams(pid, group) }
    fn kill(&self, pid: i64) { self.0.kill(pid) }
    fn alive(&self, pid: i64) -> Option<bool> { self.0.alive(pid) }
    fn found(&self) -> bool { self.0.found() }
}
fn scan(w: &World, wt: &str) { sw::herdr::cli::set_fake(Some(Rc::new(Scan(w.fake.clone(), wt.into())))); }
fn pane(w: &World, id: &str, f: impl FnOnce(&mut Value)) { w.patch(|s| { let p = s["panes"].as_array_mut().unwrap().iter_mut().find(|p| p.s("pane_id") == id).unwrap(); f(p); }); }
fn open(w: &World, ws: &str) -> bool { w.state().arr("workspaces").iter().any(|x| x.s("workspace_id") == ws) }
fn sleep_in(dir: &Path) -> std::process::Child { Command::new("sleep").arg("60").current_dir(dir).stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::null()).spawn().unwrap() }

#[test]
fn a_turn_started_during_the_process_scan_keeps_the_dirty_worktree_pane_open() {
    // its teardown leaves an unsaved file, after the first look at the checkout: the clean-up keeps it
    let w = world_with(Opts { repo: true, settings: json!({ "review.when": "never", "workspace.teardown": "echo x > unsaved.txt" }), ..Default::default() });
    let id = to_approval(&w, "Scanned");
    let t = task(&id);
    let mut server = sleep_in(Path::new(t.s("worktree"))); // something runs from it: what runs there is looked at
    scan(&w, t.s("worktree"));
    w.patch(|s| s["turnOnScan"] = json!(true));
    sw::actions::finish_line::approve(&id, None, false).unwrap();
    let c = settle(&id);
    w.patch(|s| s["turnOnScan"] = json!(false));
    let _ = server.kill(); let _ = server.wait();
    assert_eq!(c.s("stage"), "done", "{}", c.at("failure"));
    assert!(Path::new(t.s("worktree")).join("unsaved.txt").exists(), "the unsaved file stays");
    assert!(open(&w, t.at("link").s("workspace")), "a turn started meanwhile: its space stays open: {:?} {}", c.at("kept"), c.s("msg"));
    assert!(c.b("tidy") && c.at("tidy").arr("inUse").iter().any(|k| text(k).contains("a turn in its agent's terminal")), "{:?}", c.at("tidy"));
}

#[test]
fn a_dirty_merge_names_a_surviving_terminal_process_started_outside_the_worktree() {
    let w = world_with(Opts { repo: true, settings: json!({ "review.when": "never" }), ..Default::default() });
    let id = to_approval(&w, "Outside");
    let t = task(&id);
    // a real process its agent launched in its terminal, in a group of its own, working outside the worktree
    let elsewhere = w.base.join("elsewhere");
    std::fs::create_dir_all(&elsewhere).unwrap();
    let mut away = sleep_in(&elsewhere);
    scan(&w, t.s("worktree"));
    w.patch(|s| s["launched"] = json!(away.id()));
    pane(&w, t.at("link").s("pane"), |p| p["tool"] = json!(true));
    std::fs::write(Path::new(t.s("worktree")).join("unsaved.txt"), "x\n").unwrap();
    sw::actions::filing::report(&id, sw::actions::filing::Report { state: "done".into(), ..Default::default() }).unwrap();
    let c = settle(&id);
    let still = away.try_wait().unwrap().is_none();
    let _ = away.kill(); let _ = away.wait();
    assert!(c.arr("kept").iter().any(|k| text(k).contains("uncommitted changes")) && !c.b("tidy"), "{:?}", c.at("kept"));
    assert!(Path::new(t.s("worktree")).join("unsaved.txt").exists() && !open(&w, t.at("link").s("workspace")));
    assert!(still, "a kept worktree ends nothing");
    assert!(c.s("msg").contains("Still running, end it yourself: ") && c.s("msg").contains(&format!("(pid {})", away.id())), "{}", c.s("msg"));
    assert!(c.arr("stillRunning").iter().any(|s| text(s).contains(&format!("(pid {})", away.id()))), "{:?}", c.at("stillRunning"));
}
