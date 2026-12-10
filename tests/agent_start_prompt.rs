//! A start while the pane's shell is not at its prompt yet (issue #175): herdr refuses a line longer than the terminal
//! takes then (macOS: 1024 bytes). The board waits for the prompt and tries again a few times, never starts a second
//! program, and says in plain words what happened when it still could not. A start command stays under 1024 bytes.
//! The same for a pane whose shell herdr does not see yet (issue #202): `agent_pane_busy`, "not an available shell".
//! A start whose line herdr typed, then answered with an error while the program came up (DEMO-142, DEMO-144: a loaded
//! machine; "not an available shell" from a second look that finds the program there, herdr seeing it at once or only
//! later, or its answer lost): the board
//! never types it again, waits until herdr sees the agent, and when herdr never does, says the line was typed and what
//! the terminal shows.
use crate::common;
use common::*;
use serde_json::{json, Value};
use sw::json::*;

fn work() -> Value { json!({ "files": { "f.txt": "v1\n" }, "commit": "v1", "note": "Did v1." }) }
fn starts(w: &World) -> Vec<String> { calls(w).into_iter().filter(|c| c.starts_with("agent start") && !c.contains("-q --")).collect() }
fn agents(w: &World) -> usize { w.state().arr("panes").iter().filter(|p| p.at("agent").is_object()).count() }

#[test]
fn a_shell_not_at_its_prompt_the_first_time_is_waited_for_and_the_agent_starts() {
    let w = world_with(Opts { repo: true, settings: json!({ "worker.agent": "codex", "review.when": "never" }), ..Default::default() });
    w.patch(|s| s["canonical"] = json!(1));
    w.script(json!({ "worker": [work()] }));
    let id = w.add("First start");
    delegate(&id);
    let t = settle(&id);
    assert_eq!(t.s("stage"), "approval", "{} {}", t.s("msg"), t.at("failure"));
    assert_eq!(starts(&w).len(), 2, "tried once more");
    assert_eq!(agents(&w), 1);
}

#[test]
fn a_shell_never_at_its_prompt_fails_after_a_few_tries_and_says_why() {
    let w = world_with(Opts { repo: true, settings: json!({ "worker.agent": "claude" }), ..Default::default() });
    w.patch(|s| s["canonical"] = json!(99));
    let id = w.add("Never ready");
    delegate(&id);
    let t = settle(&id);
    assert_eq!(t.s("stage"), "failed");
    assert_eq!(starts(&w).len(), 1 + sw::herdr::shell_ready::RETRIES as usize, "a bounded number of tries, the hook kept");
    assert_eq!(agents(&w), 0);
    assert_eq!(t.s("msg"), "Could not start: its terminal's shell was not ready for the start command");
    let f = t.at("failure");
    assert!(f.s("next").starts_with("The board waited for the shell's prompt and tried 4 times. Wait until the task's terminal shows its prompt, then delegate again ("), "{}", f.s("next"));
    assert!(f.s("detail").contains("canonical mode with a 1024-byte limit; wait for the shell prompt and retry (tried 4 times in"), "{}", f.s("detail"));
}

#[test]
fn a_program_that_came_up_after_all_is_not_started_twice() {
    let w = world_with(Opts { repo: true, settings: json!({ "worker.agent": "codex", "review.when": "never" }), ..Default::default() });
    w.patch(|s| { s["canonical"] = json!(1); s["canonicalLate"] = json!(true); });
    w.script(json!({ "worker": [work()] }));
    let id = w.add("Came up");
    delegate(&id);
    let t = settle(&id);
    assert_eq!(t.s("stage"), "approval", "{} {}", t.s("msg"), t.at("failure"));
    assert_eq!(starts(&w).len(), 1, "no second start");
    assert_eq!(agents(&w), 1);
}

#[test]
fn a_reviewer_waits_for_the_prompt_too() {
    let w = world_with(Opts { repo: true, settings: json!({ "worker.agent": "codex", "review.when": "always", "review.agent": "codex" }), ..Default::default() });
    w.script(json!({ "worker": [work()], "reviewer": [{ "verdict": { "meets": true, "text": "Good.", "findings": [] } }] }));
    w.patch(|s| { s["canonical"] = json!(1); s["canonicalName"] = json!("-r"); }); // the reviewer's shell is not ready the first time
    let id = w.add("Reviewed");
    delegate(&id);
    let t = settle(&id);
    assert_eq!(t.s("stage"), "approval", "{} {}", t.s("msg"), t.at("failure"));
    assert_eq!(starts(&w).iter().filter(|c| c.starts_with("agent start sw-proj-1-r ")).count(), 2, "{:?}", starts(&w));
    assert!(t.at("review").b("pass"), "{}", t.at("review"));
}

#[test]
fn the_coordinator_waits_for_the_prompt_too() {
    let cw = crate::coordinator::coord_world();
    cw.patch(|s| s["canonical"] = json!(1));
    sw::coordinator::requests::send(&cw.root, "hello", false, "", &cw.socket).unwrap();
    flush(); sw::runner::drain_jobs(&|job, id, extra| { sw::jobs::run_job(job, id, extra); flush(); });
    let c = sw::coordinator::state::get(&cw.socket).unwrap_or_default();
    assert!(!c.b("error"), "{c:?}");
    assert_eq!(cw.state().arr("panes").iter().flat_map(|p| p.at("agent").arr("prompts").iter().map(text).collect::<Vec<_>>()).collect::<Vec<_>>(), vec!["hello".to_string()]);
}

#[test]
fn a_shell_herdr_does_not_see_yet_is_waited_for_and_the_agent_starts() {
    let w = world_with(Opts { repo: true, settings: json!({ "worker.agent": "claude", "review.when": "never" }), ..Default::default() });
    w.patch(|s| s["noShell"] = json!(1));
    w.script(json!({ "worker": [work()] }));
    let id = w.add("Slow shell");
    delegate(&id);
    let t = settle(&id);
    assert_eq!(t.s("stage"), "approval", "{} {}", t.s("msg"), t.at("failure"));
    assert_eq!(starts(&w).len(), 2, "tried once more");
    assert_eq!(agents(&w), 1);
}

#[test]
fn a_shell_herdr_never_sees_fails_after_a_few_tries_and_says_why() {
    let w = world_with(Opts { repo: true, settings: json!({ "worker.agent": "claude" }), ..Default::default() });
    w.patch(|s| s["noShell"] = json!(99));
    let id = w.add("No shell");
    delegate(&id);
    let t = settle(&id);
    assert_eq!(t.s("stage"), "failed");
    assert_eq!(starts(&w).len(), 1 + sw::herdr::shell_ready::RETRIES as usize, "a bounded number of tries");
    assert_eq!(agents(&w), 0);
    assert_eq!(t.s("msg"), "Could not start: its terminal was not at its shell prompt");
    let f = t.at("failure");
    assert!(f.s("next").starts_with("The board waited for the shell's prompt and tried 4 times. End what runs in the task's terminal (or close it), or wait until it shows its prompt, then delegate again"), "{}", f.s("next"));
    assert!(f.s("detail").contains("is not an available shell (tried 4 times in"), "{}", f.s("detail"));
}

#[test]
fn the_coordinator_waits_for_a_shell_herdr_does_not_see_yet() {
    let cw = crate::coordinator::coord_world();
    cw.patch(|s| s["noShell"] = json!(1));
    sw::coordinator::requests::send(&cw.root, "hello", false, "", &cw.socket).unwrap();
    flush(); sw::runner::drain_jobs(&|job, id, extra| { sw::jobs::run_job(job, id, extra); flush(); });
    let c = sw::coordinator::state::get(&cw.socket).unwrap_or_default();
    assert!(!c.b("error"), "{c:?}");
    assert_eq!(starts(&cw).len(), 2, "tried once more");
    assert_eq!(cw.state().arr("panes").iter().flat_map(|p| p.at("agent").arr("prompts").iter().map(text).collect::<Vec<_>>()).collect::<Vec<_>>(), vec!["hello".to_string()]);
}

#[test]
fn a_codex_workers_start_command_fits_a_macos_terminal_line() {
    let mine = format!("Always write tests first. {}", (0..300).map(|i| format!("word{i}")).collect::<Vec<_>>().join(" "));
    let w = world_with(Opts { repo: true, settings: json!({ "worker.agent": "codex/gpt-5.5", "worker.effort": "high", "worker.instructions": mine, "review.when": "never" }), ..Default::default() });
    w.script(json!({ "worker": [work()] }));
    let id = w.add("Fits");
    delegate(&id);
    settle(&id);
    let s = starts(&w);
    let typed = s[0].split(" -- ").nth(1).unwrap_or("");
    assert!(!typed.is_empty() && typed.len() + "codex ".len() < 1024, "{} bytes: {typed}", typed.len());
}

fn typed(w: &World) -> usize { w.state().arr("typedLines").len() }
/// A task whose first start's line herdr types, then answers `said`; it sees the agent `secs` later.
fn late(said: &str, secs: i64) -> (World, String) {
    let w = world_with(Opts { repo: true, settings: json!({ "worker.agent": "claude", "review.when": "never" }), ..Default::default() });
    sw::clock::set(Some(sw::clock::now()));
    w.patch(|s| s["typedLate"] = json!({ "secs": secs, "said": said }));
    w.script(json!({ "worker": [work()] }));
    let id = w.add("Loaded machine");
    delegate(&id);
    sw::clock::set(None);
    (w, id)
}

/// DEMO-142 and DEMO-144 as their logs tell it: the first start types the line, herdr answers "not an available shell"
/// and already sees claude in the pane. The board took it for an agent there before the start and failed at once
/// ("What herdr said: agent target pane … is not an available shell", with no "(tried … times)").
#[test]
fn a_line_typed_whose_agent_herdr_already_sees_is_the_starts_own() {
    let (w, id) = late("busy", 0);
    let t = settle(&id);
    assert_eq!(t.s("stage"), "approval", "{} {}", t.s("msg"), t.at("failure"));
    assert_eq!(typed(&w), 1, "the line typed once");
    assert_eq!(starts(&w).len(), 1, "never started again: {:?}", starts(&w));
    assert_eq!(agents(&w), 1);
}

#[test]
fn a_line_typed_and_refused_as_no_shell_is_waited_for_not_typed_again() {
    let (w, id) = late("busy", 40);
    let t = settle(&id);
    assert_eq!(t.s("stage"), "approval", "{} {}", t.s("msg"), t.at("failure"));
    assert_eq!(typed(&w), 1, "the line typed once");
    assert_eq!(starts(&w).len(), 1, "never started again: {:?}", starts(&w));
    assert_eq!(agents(&w), 1);
    assert!(w.state().i("seenAfter") >= 40_000, "it waited 40 s for herdr to see the agent: {}", w.state().i("seenAfter"));
}

#[test]
fn a_line_typed_whose_answer_was_lost_is_waited_for_not_typed_again() {
    let (w, id) = late("lost", 25);
    let t = settle(&id);
    assert_eq!(t.s("stage"), "approval", "{} {}", t.s("msg"), t.at("failure"));
    assert_eq!(typed(&w), 1);
    assert_eq!(starts(&w).len(), 1, "{:?}", starts(&w));
    assert_eq!(agents(&w), 1);
}

#[test]
fn an_agent_herdr_never_sees_fails_saying_the_line_was_typed_and_what_the_terminal_shows() {
    let (w, id) = late("busy", -1);
    let t = settle(&id);
    assert_eq!(t.s("stage"), "failed");
    assert_eq!(starts(&w).len(), 1, "never typed again: {:?}", starts(&w));
    assert_eq!(t.s("msg"), "Could not start: its start command was typed, but herdr did not see claude come up");
    let f = t.at("failure");
    assert!(f.s("next").starts_with("The board typed it once, waited for claude and did not type it again."), "{}", f.s("next"));
    let d = f.s("detail");
    assert!(d.contains("claude's start command was typed in its terminal once, and not again, but herdr did not see claude come up within 120 s"), "{d}");
    assert!(d.contains("What its terminal shows last: user@host:") && d.contains("$ claude "), "{d}");
}

#[test]
fn the_line_seen_as_typed_is_the_last_one_at_the_prompt() {
    let p = sw::herdr::typed_start::pending;
    let cmd = "claude --session-id 1529097d-6ae5-468f-8634-b0344dfc2725 --permission-mode auto --model claude-opus-5-5";
    // Wrapped by a narrow terminal, as DEMO-144's was.
    assert!(p("me@vm:~/w$ export A=1\nme@vm:~/w$ claude --session-id 1529097d-6ae5-468f-8\n634-b0344dfc2725 --permission-mode auto --mod\nel claude-opus-5-5\n", cmd));
    assert!(!p("me@vm:~/w$ claude --session-id 1529097d-6ae5-468f-8634-b0344dfc2725 --permission-mode auto --model claude-opus-5-5\nerror: unknown option\nme@vm:~/w$ \n", cmd), "the program quit: its prompt is back");
    assert!(!p("me@vm:~/w$ \n", cmd), "nothing typed");
}
