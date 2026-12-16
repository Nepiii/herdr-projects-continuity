//! A merged task whose agent left a process running in its terminal (a dev server, an ssh) is cleaned up at once all
//! the same: its space closes, the process is ended by a stop's rules and named on its line, and archive is never
//! needed nor refused as "busy cleaning up after its merge". A worktree kept for its unsaved files stays, its space
//! closes, and what still runs from it is named as archive names it.
use crate::common;
use common::*;
use serde_json::{json, Value};
use std::path::Path;
use std::process::{Command, Stdio};
use sw::json::*;

fn pane(w: &World, id: &str, f: impl FnOnce(&mut Value)) { w.patch(|s| { let p = s["panes"].as_array_mut().unwrap().iter_mut().find(|p| p.s("pane_id") == id).unwrap(); f(p); }); }
fn open(w: &World, ws: &str) -> bool { w.state().arr("workspaces").iter().any(|x| x.s("workspace_id") == ws) }
/// A task merged while its agent's pane holds `flag: value`: the task before the merge and as it then is. The flag is taken off afterwards, as the fake's processes are one set for every pane.
fn merged(w: &World, flag: &str, value: Value) -> (Obj, Obj) {
    let n = format!("{flag}-{}", text(&value));
    w.script(json!({ "worker": [{ "files": { format!("{n}.txt"): "x\n" }, "commit": n, "note": "Did it." }] }));
    let id = w.add(&format!("Task {n}"));
    delegate(&id);
    let t = settle(&id);
    assert_eq!(t.s("stage"), "approval", "{}", t.at("failure"));
    pane(w, t.at("link").s("pane"), |p| p[flag] = value);
    sw::actions::finish_line::approve(&id, None, false).unwrap();
    let c = settle(&id);
    assert_eq!(c.s("stage"), "done", "{}", c.at("failure"));
    w.patch(|s| for p in s["panes"].as_array_mut().unwrap() { p[flag] = json!(false); });
    (t, c)
}

#[test]
fn a_dev_server_or_an_ssh_its_agent_left_running_is_ended_and_its_space_closes_after_the_merge() {
    let w = world_with(Opts { repo: true, settings: json!({ "review.when": "never" }), ..Default::default() });
    // a dev server it started in a group of its own, an ssh a shell started
    for (flag, value, pid, words) in [("tool", json!(true), 2, "node …/dev-server.js (pid 2)"), ("child", json!("ssh-shell"), 3, "sleep 600 (pid 3)")] {
        let (t, c) = merged(&w, flag, value);
        assert!(c.b("cleaned") && !c.b("kept") && !c.b("tidy"), "{flag}: {:?} {}", c.at("kept"), c.s("msg"));
        assert!(!open(&w, t.at("link").s("workspace")) && !Path::new(t.s("worktree")).exists(), "{flag}: its space and worktree are gone");
        assert!(w.state().arr("killed").contains(&json!(pid)), "{flag}: {:?}", w.state().at("killed"));
        assert!(c.s("msg").contains(&format!("Ended what it started: {words}.")), "{flag}: {}", c.s("msg"));
        sw::actions::archive::archive(c.s("id")).unwrap_or_else(|e| panic!("{flag}: archive refused: {}", e.msg));
    }
}

#[test]
fn a_worktree_kept_for_its_unsaved_files_closes_its_space_and_names_what_still_runs_from_it() {
    let w = world_with(Opts { repo: true, settings: json!({ "review.when": "never" }), ..Default::default() });
    let id = to_approval(&w, "Kept");
    let t = task(&id);
    pane(&w, t.at("link").s("pane"), |p| p["tool"] = json!(true)); // its agent left a dev server beside it
    std::fs::write(Path::new(t.s("worktree")).join("unsaved.txt"), "x\n").unwrap();
    let mut server = Command::new("sleep").arg("60").current_dir(t.s("worktree")).stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::null()).spawn().unwrap();
    sw::actions::filing::report(&id, sw::actions::filing::Report { state: "done".into(), ..Default::default() }).unwrap();
    let c = settle(&id);
    let wt = std::fs::canonicalize(t.s("worktree")).unwrap().display().to_string();
    let named = format!("sleep 60 (pid {}), in {wt}", server.id());
    let still = server.try_wait().unwrap().is_none();
    let _ = server.kill(); let _ = server.wait();
    assert!(c.arr("kept").iter().any(|k| text(k).contains("uncommitted changes")) && !c.b("tidy"), "{:?}", c.at("kept"));
    assert!(Path::new(t.s("worktree")).join("unsaved.txt").exists(), "the unsaved file stays");
    assert!(!open(&w, t.at("link").s("workspace")), "its space is closed");
    assert!(still, "a kept worktree ends nothing");
    // what runs from it, and the dev server its agent launched, which outlives the space (the fake's pid 2: its words
    // change once the pane is gone)
    assert!(c.s("msg").contains(&format!("Still running, end it yourself: {named}; ")) && c.s("msg").ends_with("(pid 2)."), "{}", c.s("msg"));
    assert!(c.arr("stillRunning").len() == 2 && c.arr("stillRunning")[0] == json!(named) && text(&c.arr("stillRunning")[1]).ends_with("(pid 2)"), "{:?}", c.at("stillRunning"));
}
