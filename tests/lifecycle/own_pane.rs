//! A task's agent started again by the board after herdr restarted (PRJ-106, MNG-10): the saved pane id now names a
//! terminal the task was never seen in, or a shell or another program outside its working folder. The board starts its
//! agent in a pane of its own, in its working folder, and that agent is the task's: its `ready` is taken.
use crate::common;
use common::*;
use serde_json::json;
use sw::json::*;

/// herdr restarted: the pane under the task's id has a new terminal and its shell came back in another folder.
fn restarted_elsewhere(w: &World, pane: &str, cwd: &str, agent: serde_json::Value) {
    w.patch(|s| { for p in s["panes"].as_array_mut().unwrap() { if p.s("pane_id") == pane { p["terminal_id"] = json!("term_after_restart"); p["cwd"] = json!(cwd); p["agent"] = agent.clone(); } } });
}
/// What `report` does from that pane: it asks the board whose agent runs there (cli/mod.rs: `caller`).
fn ready_from(w: &World, id: &str, pane: &str) -> Result<(), String> {
    let all = sw::store::tasks::list(sw::store::tasks::ListOpts { include_archived: true, attempts: true, ..Default::default() });
    let own = sw::flow::pane_owner::whose(all, &w.socket, pane).filter(|(t, _)| t.s("id") == id).map(|(_, r)| r).unwrap_or("");
    sw::actions::filing::report(id, sw::actions::filing::Report { state: "ready".into(), own, ..Default::default() }).map(|_| ()).map_err(|e| e.msg)
}
fn agent_pane(w: &World, id: &str) -> serde_json::Value { w.pane_of(&task(id)) }

#[test]
fn an_agent_the_board_starts_again_after_herdr_restarted_works_in_its_worktree_and_its_ready_is_taken() {
    let w = world();
    w.script(json!({ "worker": [{ "status": "working" }, { "status": "working" }, { "status": "working" }, { "status": "working" }] }));
    let id = w.add("Restarted");
    delegate(&id);
    let t = settle(&id);
    let (pane, wt) = (t.at("link").t("pane"), t.t("worktree"));
    let home = sw::store::files::user_home().display().to_string();
    // Its program ended, then herdr restarted: same pane id, a new terminal, its shell in the home folder.
    restarted_elsewhere(&w, &pane, &home, serde_json::Value::Null);
    // Stop, another program, delegate again: the board starts it itself.
    sw::actions::talk::stop(&id).unwrap();
    delegate_with(&id, json!({ "worker.agent": "codex" }));
    settle(&id);
    let p = agent_pane(&w, &id);
    assert!(p.at("agent").is_object(), "its agent runs in its linked pane: {p}");
    assert_eq!(p.s("cwd"), wt, "in its worktree, not where the old shell was");
    assert_eq!(p.at("agent").s("kind"), "codex", "the program it was changed to");
    ready_from(&w, &id, p.s("pane_id")).unwrap();
    // A reply after the same restart (the restart job) does the same.
    let id2 = w.add("Replied");
    delegate(&id2);
    let t2 = settle(&id2);
    let pane2 = t2.at("link").t("pane");
    restarted_elsewhere(&w, &pane2, &home, serde_json::Value::Null);
    sw::actions::talk::tell(&id2, "go on", false).unwrap();
    settle(&id2);
    let p2 = agent_pane(&w, &id2);
    assert!(p2.at("agent").is_object(), "{p2}");
    assert_eq!(p2.s("cwd"), t2.s("worktree"));
    ready_from(&w, &id2, p2.s("pane_id")).unwrap();
}

#[test]
fn a_pane_where_another_program_runs_outside_the_task_s_folder_is_never_typed_into() {
    let w = world();
    w.script(json!({ "worker": [{ "status": "working" }, { "status": "working" }] }));
    let id = w.add("Taken pane");
    delegate(&id);
    let t = settle(&id);
    let pane = t.at("link").t("pane");
    let home = sw::store::files::user_home().display().to_string();
    // herdr came back with another conversation in its pane, in the home folder, in the terminal the board saved.
    let term = w.pane_of(&t).t("terminal_id");
    w.patch(|s| { for p in s["panes"].as_array_mut().unwrap() { if p.s("pane_id") == pane { p["cwd"] = json!(home); p["agent"] = json!({ "kind": "codex", "name": "other", "status": "done", "seq": 1, "prompts": [] }); } } });
    assert_eq!(w.pane_of(&t).t("terminal_id"), term);
    let before = calls(&w).len();
    sw::actions::talk::tell(&id, "go on", false).unwrap();
    settle(&id);
    let typed: Vec<String> = calls(&w)[before..].iter().filter(|c| c.contains(&pane) && (c.starts_with("pane run") || c.starts_with("agent prompt") || c.starts_with("agent start") || c.starts_with("pane send-text"))).cloned().collect();
    assert!(typed.is_empty(), "nothing goes into the other program's pane: {typed:?}");
    assert!(prompts(&w, &pane).is_empty(), "the other program was told nothing");
    let p = agent_pane(&w, &id);
    assert_ne!(p.s("pane_id"), pane);
    assert_eq!(p.s("cwd"), t.s("worktree"));
    assert!(p.at("agent").is_object(), "{p}");
    ready_from(&w, &id, p.s("pane_id")).unwrap();
}

#[test]
fn its_own_agent_still_at_work_in_its_worktree_after_herdr_restarted_gets_the_reply_and_no_second_program() {
    let w = world();
    w.script(json!({ "worker": [{ "status": "working" }, { "status": "working" }] }));
    let id = w.add("Still there");
    delegate(&id);
    let t = settle(&id);
    let pane = t.at("link").t("pane");
    // herdr restarted: a new terminal, its agent still in its worktree, before any reading adopted it.
    w.patch(|s| { for p in s["panes"].as_array_mut().unwrap() { if p.s("pane_id") == pane { p["terminal_id"] = json!("term_after_restart"); } } });
    let before = starts(&w).len();
    sw::actions::talk::tell(&id, "go on", false).unwrap();
    settle(&id);
    assert_eq!(starts(&w).len(), before, "no second program");
    assert_eq!(task(&id).at("link").s("pane"), pane);
    assert!(prompts(&w, &pane).iter().any(|p| p.contains("go on")), "{:?}", prompts(&w, &pane));
}
