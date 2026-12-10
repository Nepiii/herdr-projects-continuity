//! The keeper at rest: with nothing changing, a tick reads no saved conversation again and asks herdr nothing pane by
//! pane (tail_kept.rs, herdr/seen.rs). The case seen on 09/12/2026: seven coordinators and a dozen tasks, the keeper at
//! 88 % of a core, reading 3.4 MB a second and starting a dozen herdr commands a second.
use crate::common;
use common::*;
use serde_json::json;
use sw::json::*;

fn drain() { flush(); sw::runner::drain_jobs(&|job, id, extra| { sw::jobs::run_job(job, id, extra); flush(); }); }
fn tick(w: &World) { sw::keeper::tick_once(&w.socket, true); drain(); }
fn append(file: &std::path::Path, text: &str) { use std::io::Write; std::fs::OpenOptions::new().append(true).open(file).unwrap().write_all(text.as_bytes()).unwrap(); }
/// What herdr was asked during one more tick.
fn asked_by_a_tick(w: &World) -> Vec<String> { let n = calls(w).len(); tick(w); calls(w)[n..].to_vec() }

#[test]
fn a_tick_with_nothing_changed_reads_no_conversation_again_and_asks_herdr_once_per_list() {
    let w = world_with(Opts { repo: true, settings: json!({ "coordinator.agent": "claude", "worker.agent": "claude", "review.when": "never" }), ..Default::default() });
    let home = w.base.join("home-coord");
    std::fs::create_dir_all(&home).unwrap();
    unsafe { std::env::set_var("HERDR_PROJECTS_COORDINATOR_DIR", &home) };
    sw::clock::set(Some(sw::clock::now()));
    // A coordinator that answered, and a task whose agent works on: both have a saved conversation the tick looks at.
    w.script(json!({ "coordinator": [{ "said": "ready" }], "worker": [{ "note": "Working.", "ready": false }] }));
    let socket = sw::herdr::cli::current_socket();
    sw::coordinator::requests::send(&w.root, "Say ready.", false, "", &socket).unwrap();
    drain();
    let id = w.add("Sort the mail");
    delegate(&id);
    settle(&id);
    let pane = task(&id).at("link").t("pane");
    set_status(&w, &pane, "working");
    // A look at it from hours ahead, as a test of the same process with the same task id leaves it (or a clock set
    // back): the next look is not held back for it.
    let mut ahead = task(&id);
    ahead.put("stage", "working"); ahead.put("live", json!({ "status": "working" }));
    sw::keeper::refresh_said(&[ahead], sw::clock::now() + 4 * 3_600_000);
    // Its conversation, where Claude Code keeps it: a turn under way.
    let t = task(&id);
    let real = std::fs::canonicalize(sw::store::repos::cwd_of(&t)).unwrap().display().to_string();
    let file = std::path::Path::new(&std::env::var("CLAUDE_CONFIG_DIR").unwrap()).join("projects").join(real.chars().map(|c| if c.is_ascii_alphanumeric() { c } else { '-' }).collect::<String>()).join(format!("{}.jsonl", t.s("session")));
    std::fs::create_dir_all(file.parent().unwrap()).unwrap();
    std::fs::write(&file, format!("{}\n", json!({ "type": "user", "uuid": "u1", "timestamp": "2026-12-09T17:00:00Z", "message": { "role": "user", "content": "Sort the mail" } }))).unwrap();
    let filler = format!("{}\n", json!({ "type": "system", "content": "x".repeat(200_000) }));
    append(&file, &filler);
    // Its autopilot on: it looks at the board each tick (autopilot/events.rs).
    sw::autopilot::record::change(&sw::coordinator::co::Co::top(&socket), |ap, _| { ap.put("on", true); true }).unwrap();
    for _ in 0..3 { tick(&w); sw::clock::advance(6000); }
    let read = sw::agents::tail_kept::bytes_read();
    let state = sw::coordinator::state::dir_of(&socket).join("state.json");
    let written = std::fs::metadata(&state).and_then(|m| m.modified()).unwrap();
    let seen_at = task(&id).at("last").i("at");
    let asked = asked_by_a_tick(&w);
    sw::clock::advance(6000);
    let asked_again = asked_by_a_tick(&w);
    assert_eq!(sw::agents::tail_kept::bytes_read(), read, "no conversation read again: nothing was written to one");
    assert_eq!(task(&id).at("last").i("at"), seen_at, "herdr's reading of its agent, unchanged, keeps its time: the task is not written again for it");
    assert_eq!(std::fs::metadata(&state).and_then(|m| m.modified()).unwrap(), written, "the coordinator's state is not written again with nothing new");
    for a in [&asked, &asked_again] {
        assert!(!a.iter().any(|c| c.starts_with("agent get") || c.starts_with("pane get")), "one look at a pane is no command of its own: {a:?}");
        for list in ["agent list", "pane list"] { assert!(a.iter().filter(|c| c.starts_with(list)).count() <= 1, "{list} once per tick: {a:?}"); }
    }
    // Something written to a conversation is read, and only what was added.
    let size = std::fs::metadata(&file).unwrap().len();
    let line = format!("{}\n", json!({ "type": "assistant", "uuid": "late", "timestamp": "2026-12-09T18:00:00Z", "message": { "id": "m-late", "role": "assistant", "content": [{ "type": "text", "text": "Still sorting." }] } }));
    append(&file, &line);
    sw::clock::advance(6000);
    tick(&w);
    let more = sw::agents::tail_kept::bytes_read() - read;
    assert!(more >= line.len() as u64 && more < line.len() as u64 + 1024, "only the end added is read: {more} bytes of a {size}-byte file");
    assert_eq!(task(&id).s("said"), "Still sorting.");
    unsafe { std::env::remove_var("HERDR_PROJECTS_COORDINATOR_DIR") };
}
