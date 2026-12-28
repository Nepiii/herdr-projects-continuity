//! A yes given before a message does not cover what the message asks for, also one kept while the agent is started again
//! (actions/starting.rs): the work waits for a new yes. With no message, or the board's own words, the yes stands.
use super::*;
use std::path::Path;

fn commit(dir: &Path, file: &str, body: &str) { std::fs::write(dir.join(file), body).unwrap(); git(dir, &["add", "-A"]); git(dir, &["commit", "-qm", file]); }
/// Approved, then in conflict with main: its agent repairs that, and has exited.
fn repairing(merge_by: &str) -> (World, String) {
    let w = world_with(Opts { repo: true, settings: json!({ "review.when": "never", "workspace.cleanup": false }), ..Default::default() });
    w.script(json!({ "worker": [{ "files": { "a.txt": "from the agent\n" }, "commit": "agent", "note": "Changed a.txt." }, { "note": null, "status": "working" }] }));
    let id = w.add("Repairs");
    delegate(&id);
    assert_eq!(settle(&id).s("stage"), "approval");
    commit(&w.root, "a.txt", "from main\n");
    finish_line::approve(&id, None, false).unwrap();
    let t = settle(&id);
    assert!(t.s("stage") == "working" && t.b("mergeIntent"), "{} {}", t.s("stage"), t.s("msg"));
    sw::store::settings::change::set_value("merge.by", &json!(merge_by), &sw::store::settings::lookup::Scope::task(&t)).unwrap();
    exits(&w, &id);
    w.script(json!({ "worker": [{ "note": null, "status": "working" }] }));
    (w, id)
}
/// Its agent resolves the conflict, does what else it was asked, and reports.
fn repaired(w: &World, id: &str) -> Obj {
    let t = task(id);
    let tree = Path::new(t.s("worktree"));
    let _ = common::worktrees::git(tree, &["merge", "-q", "main"]);
    commit(tree, "a.txt", "merged\n"); commit(tree, "extra.txt", "extra\n");
    ready(id); leaves_note(id, "Resolved.");
    let pane = t.at("link").t("pane");
    w.patch(|s| { let seq = s.i("seq") + 1; s["seq"] = json!(seq); for p in s["panes"].as_array_mut().unwrap() { if p.s("pane_id") == pane { p["agent"]["status"] = json!("done"); p["agent"]["seq"] = json!(seq); p["agent"]["completion"] = json!(seq); } } });
    settle(id)
}

#[test]
fn a_message_kept_while_the_agent_is_started_again_takes_the_yes_back() {
    for merge_by in ["you", "itself"] {
        let (w, id) = repairing(merge_by);
        finish_line::retry(&id).unwrap();
        let me = id.clone();
        during_start(move || assert!(talk::reply(&me, "ALSO-DO-EXTRA", "you").unwrap().msg.contains("kept")));
        let t = settle(&id);
        assert!(!t.b("mergeIntent") && t.b("requireApproval"), "{merge_by}: {} {}", t.at("mergeIntent"), t.at("requireApproval"));
        once_in_order(&given(&w, &id), &["ALSO-DO-EXTRA"]);
        let t = repaired(&w, &id);
        assert_eq!(t.s("stage"), "approval", "{merge_by}: {} {}", t.s("msg"), t.at("failure"));
        assert!(!w.root.join("extra.txt").exists());
        finish_line::approve(&id, None, false).unwrap(); // the new yes covers it
        assert_eq!(settle(&id).s("stage"), "done");
        assert!(w.root.join("extra.txt").exists());
    }
}

#[test]
fn with_no_message_or_the_boards_own_words_the_yes_stands() {
    for own in [false, true] {
        let (w, id) = repairing("you");
        finish_line::retry(&id).unwrap();
        let me = id.clone();
        if own { during_start(move || { talk::tell(&me, "BOARD-WORDS", true).unwrap(); }); }
        assert!(settle(&id).b("mergeIntent"), "{own}");
        assert_eq!(repaired(&w, &id).s("stage"), "done", "{own}");
    }
}

#[test]
fn a_turn_typed_in_the_terminal_while_the_agent_is_started_again_takes_the_yes_back() {
    let (w, id) = repairing("you");
    finish_line::retry(&id).unwrap();
    let me = id.clone();
    during_start(move || {
        // no turn of the board's is open: the one herdr sees is the human's
        sw::store::tasks::patch(&me, |t| { t.put("turnOpen", false); t.put("expectedWake", Value::Null); }).unwrap();
        let t = task(&me);
        assert!(sw::actions::starting::on_its_way(&t) && t.b("mergeIntent"));
        let seq = t.at("last").i("seq").max(t.at("handled").i("seq")) + 100;
        let a = json!({ "agent": t.s("agent"), "agent_status": "working", "state_change_seq": seq, "completion_seq": t.at("last").at("comp"), "terminal_id": t.at("link").s("terminal"), "pane_id": t.at("link").s("pane") });
        sw::hook::apply(&me, &a, &sw::herdr::Herdr::new(Some(sw::herdr::cli::current_socket())));
        let t = task(&me);
        assert!(!t.b("mergeIntent") && t.b("requireApproval"), "{} {}", t.at("mergeIntent"), t.at("last"));
    });
    settle(&id);
    assert_eq!(starts(&w).len(), 2);
}

#[test]
fn a_kept_message_marks_the_review_stale_as_any_message_does_and_leaves_the_start_alone() {
    let (w, id) = repairing("you");
    sw::store::tasks::patch(&id, |t| { t.put("review", json!({ "pass": true, "text": "Fine." })); t.put("cutRetry", json!({ "tries": 1, "keepIntent": true })); }).unwrap();
    finish_line::retry(&id).unwrap();
    let me = id.clone();
    during_start(move || {
        let armed = task(&me).at("armedAt").clone();
        say(&me, "WORD-ONE");
        let t = task(&me);
        assert!(t.at("review").b("stale") && !t.b("cutRetry") && !t.b("mergeIntent"));
        assert_eq!((t.s("stage"), t.at("armedAt")), ("working", &armed));
    });
    settle(&id);
    assert_eq!(starts(&w).len(), 2);
}
