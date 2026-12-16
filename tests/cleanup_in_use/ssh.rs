//! An MCP server the agent reaches over ssh (`ssh -o BatchMode=yes … mcp <project>`) is its own helper, though its output
//! is `/dev/null`: a socket in, its errors to the agent, the agent its parent. A done task with one is cleaned up. Take
//! any one of the four away and it is a command its agent left running: ended, and the space closes all the same.
use crate::common;
use common::*;
use serde_json::{json, Value};
use sw::herdr::quiet_helper::{quiet, End, Streams};
use sw::json::*;

fn kept(t: &Obj) -> String { t.arr("kept").first().map(text).unwrap_or_default() }
fn pane(w: &World, id: &str, f: impl FnOnce(&mut Value)) { w.patch(|s| { let p = s["panes"].as_array_mut().unwrap().iter_mut().find(|p| p.s("pane_id") == id).unwrap(); f(p); }); }
/// A task merged while pid 3 beside its agent is `child` (one of the fake's `ssh…` processes): the task as it then is.
fn merged_with(w: &World, child: &str) -> Obj {
    w.script(json!({ "worker": [{ "files": { format!("{child}.txt"): "x\n" }, "commit": child, "note": "Did it." }] }));
    let id = w.add(&format!("Task {child}"));
    delegate(&id);
    let t = settle(&id);
    assert_eq!(t.s("stage"), "approval", "{}", t.at("failure"));
    pane(w, t.at("link").s("pane"), |p| p["child"] = json!(child));
    sw::actions::finish_line::approve(&id, None, false).unwrap();
    let c = settle(&id);
    assert_eq!(c.s("stage"), "done", "{}", c.at("failure"));
    w.patch(|s| for p in s["panes"].as_array_mut().unwrap() { p["child"] = json!(false); }); // one set of processes for every pane
    c
}

#[test]
fn an_mcp_server_over_ssh_is_the_agent_s_own_and_its_task_is_cleaned_up() {
    let w = world_with(Opts { repo: true, settings: json!({ "review.when": "never" }), ..Default::default() });
    let t = merged_with(&w, "ssh");
    assert!(!t.b("kept") && t.b("cleaned"), "{}", kept(&t));
}

#[test]
fn the_same_process_started_by_a_shell_or_wired_otherwise_is_ended_and_its_task_is_cleaned_up() {
    let w = world_with(Opts { repo: true, settings: json!({ "review.when": "never" }), ..Default::default() });
    for child in ["ssh-shell", "ssh-pipe", "ssh-out", "ssh-null"] {
        let t = merged_with(&w, child);
        assert!(!t.b("kept") && t.b("cleaned") && t.s("msg").contains("Ended what it started: sleep 600 (pid 3)."), "{child}: {} {}", kept(&t), t.s("msg"));
    }
}

#[test]
fn the_rule_takes_a_socket_in_nothing_out_errors_to_the_agent_and_the_agent_as_parent() {
    let s = |input, output, errors| Streams { input, output, errors };
    let agent = [10, 11];
    // the ssh MCP server: stdin and stderr on sockets the agent holds, stdout on /dev/null, a child of the agent
    assert!(quiet(s(End::Socket, End::Null, End::Socket), Some(10), &agent));
    assert!(quiet(s(End::Socket, End::Null, End::Pipe), Some(11), &agent), "its program under an npm wrapper is the agent too");
    // a command of yours, or one a shell started: `node server.js > /dev/null 2>&1 &`, `cmd < /dev/null > /dev/null`
    assert!(!quiet(s(End::Socket, End::Null, End::Socket), Some(99), &agent), "started by a shell");
    assert!(!quiet(s(End::Socket, End::Null, End::Socket), None, &agent), "its parent cannot be told");
    assert!(!quiet(s(End::Pipe, End::Null, End::Socket), Some(10), &agent), "a pipe in");
    assert!(!quiet(s(End::Other, End::Null, End::Null), Some(10), &agent), "a dev server sent to /dev/null");
    assert!(!quiet(s(End::Socket, End::Other, End::Socket), Some(10), &agent), "its output to a file or the terminal");
    assert!(!quiet(s(End::Socket, End::Null, End::Null), Some(10), &agent), "its errors on /dev/null");
    assert!(!quiet(s(End::Socket, End::Null, End::Other), Some(10), &agent), "its errors on the terminal");
}

#[test]
fn real_programs_a_child_on_a_socket_with_its_output_on_dev_null_is_read_as_such() {
    use std::os::fd::OwnedFd;
    use std::process::{Command, Stdio};
    let (input, mine) = std::os::unix::net::UnixStream::pair().unwrap();
    let (errors, mine_too) = std::os::unix::net::UnixStream::pair().unwrap();
    let mut c = Command::new("sleep").arg("30").stdin(Stdio::from(OwnedFd::from(input))).stdout(Stdio::null()).stderr(Stdio::from(OwnedFd::from(errors))).spawn().unwrap();
    let me = std::process::id() as i64;
    let pid = c.id() as i64;
    let read = sw::herdr::quiet_helper::real_streams(pid, &[me]);
    let parent = sw::herdr::quiet_helper::real_parent(pid);
    let _ = c.kill(); let _ = c.wait();
    drop((mine, mine_too));
    assert_eq!(parent, Some(me));
    assert_eq!(read, Some(Streams { input: End::Socket, output: End::Null, errors: End::Socket }));
}
