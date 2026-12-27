//! The board's fixed rules for an agent: a line is left out only where the plugin refuses what it forbids (the guards
//! of a Claude Code agent, `repo.documents`), and the line of a wait follows `report.motifs`.
use crate::common;
use common::pilot::{in_pane, ok};
use common::*;
use serde_json::json;
use std::cell::Cell;
use std::rc::Rc;
use sw::delegate::rules::rules;
use sw::herdr::cli::{Fake, Ran};
use sw::json::*;

const NO_WAIT: &str = "Never wait for something with sleep";
const OWN_FOLDER: &str = "Never write into the board's own folder";
/// What the guard against waiting does not refuse stays said.
const STILL_NO_WAIT: &str = "Never wait for something with a polling loop or a job wait: when nothing is left to do but wait, end your turn (with the report that fits). The board wakes you when what you wait for happens: a message from the human, a task you wait for done.";
const NO_REPORT: &str = "never goes into the repo";
const CHOICE: &str = "--choix --question";
/// The line of a wait as it was before motifs, after the command.
const WAIT: &str = "report proj/1 --state blocked --motif <regle-metier|acces|message-tiers|outil-en-panne|choix-code-local|test-local> --msg";

/// A task whose agent is started on this program, its hooks on.
fn start(agent: &str, repo: Value) -> (World, String) {
    let w = world_with(Opts { repo: true, settings: json!({ "worker.agent": agent, "repos": { "proj": { "repo": repo } } }), ..Default::default() });
    unsafe { std::env::remove_var("HERDR_PROJECTS_NO_HOOK"); }
    let id = started(&w);
    (w, id)
}
fn started(w: &World) -> String {
    w.script(json!({ "worker": [{ "status": "working" }] }));
    let id = w.add("Add a page");
    delegate(&id);
    let t = settle(&id);
    assert_eq!(t.s("stage"), "working", "{}", t.at("failure"));
    id
}
/// All its agent was given at its start: the start line, the rules file, the first prompt.
fn given(w: &World, id: &str) -> String {
    let file = std::fs::read_to_string(sw::store::files::dir_of(id).join("rules.md")).unwrap_or_default();
    let first = w.state().arr("panes").iter().find_map(|p| p.at("agent").arr("prompts").first().map(text)).unwrap_or_default();
    [calls(w).join("\n"), file, first].join("\n")
}
fn require() { in_pane_none(); ok(&["set", "report.motifs", "required"]); }
fn in_pane_none() { unsafe { std::env::remove_var("HERDR_PANE_ID"); } }

#[test]
fn a_claude_agent_with_its_guards_is_not_told_what_they_refuse() {
    let (w, id) = start("claude", json!({ "documents": ["docs"] }));
    let said = given(&w, &id);
    assert!(said.contains("Rules for this task"), "{said}");
    for gone in [NO_WAIT, OWN_FOLDER, NO_REPORT, "in no folder"] { assert!(!said.contains(gone), "{gone}: {said}"); }
    // What no refusal holds stays: a job wait, a loop with no sleep, a report in a folder for documents.
    for kept in [STILL_NO_WAIT, "is never committed, not even in docs. Save it in "] { assert!(said.contains(kept), "{kept}: {said}"); }
    // What it cannot see otherwise stays.
    for kept in ["Do nothing to the work board beyond your own task", "The board gives the human a private link to it", "index.html (one page that stands by itself) or report.md", "closing-note.md", "--state ready", "--state dropped"] { assert!(said.contains(kept), "{kept}: {said}"); }
    assert!(said.contains(&format!("{}/", sw::research::report_folder(&task(&id)).display())));
}

#[test]
fn a_program_without_the_guards_keeps_both_lines() {
    for agent in ["codex", "pi", "opencode"] {
        let (w, id) = start(agent, json!({ "documents": ["docs"] }));
        let said = given(&w, &id);
        for kept in [NO_WAIT, OWN_FOLDER] { assert!(said.contains(kept), "{agent}, {kept}: {said}"); }
        assert!(!said.contains(NO_REPORT), "a committed report is refused whatever the program: {said}");
    }
}

#[test]
fn a_claude_agent_whose_hooks_are_not_passed_keeps_both_lines() {
    let w = world();
    let id = started(&w);
    let said = given(&w, &id);
    for kept in [NO_WAIT, OWN_FOLDER] { assert!(said.contains(kept), "{kept}: {said}"); }
}

/// The world's herdr, whose first start with the launch settings fails.
struct NoSettings { inner: Rc<herdr::FakeHerdr>, failed: Cell<bool> }
impl Fake for NoSettings {
    fn run(&self, args: &[String], input: &str) -> Ran {
        if args.iter().any(|a| a == "start") && args.iter().any(|a| a == "--settings") && !self.failed.replace(true) {
            return Ran { status: 1, stderr: r#"{"error":{"code":"internal","message":"timed out waiting for agent startup"}}"#.into(), stdout: String::new() };
        }
        self.inner.run(args, input)
    }
    fn kids(&self, pid: i64) -> Vec<i64> { self.inner.kids(pid) }
    fn wired_to(&self, pid: i64, group: &[i64]) -> Option<bool> { self.inner.wired_to(pid, group) }
    fn kill(&self, pid: i64) { self.inner.kill(pid) }
}

#[test]
fn a_claude_agent_started_again_without_its_hooks_is_told_both_lines() {
    let w = world();
    unsafe { std::env::remove_var("HERDR_PROJECTS_NO_HOOK"); }
    let herdr = Rc::new(NoSettings { inner: w.fake.clone(), failed: Cell::new(false) });
    sw::herdr::cli::set_fake(Some(herdr.clone()));
    let id = started(&w);
    assert!(herdr.failed.get() && task(&id).at("hooked") == &json!(false));
    let said = given(&w, &id);
    for kept in [NO_WAIT, OWN_FOLDER] { assert!(said.contains(kept), "{kept}: {said}"); }
}

#[test]
fn the_rules_said_again_to_a_claude_agent_that_runs_without_its_hooks_hold_both_lines() {
    let w = world();
    unsafe { std::env::remove_var("HERDR_PROJECTS_NO_HOOK"); }
    let mut t = task(&w.add("Add a page"));
    t.put("agent", "claude"); t.put("researchTurned", true);
    for (hooked, told) in [(false, true), (true, false)] {
        t.put("hooked", hooked);
        let said = sw::delegate::rules::turned_words(&t);
        for l in [NO_WAIT, OWN_FOLDER] { assert_eq!(said.contains(l), told, "{hooked}, {l}: {said}"); }
    }
}

#[test]
fn a_repo_with_no_folders_for_documents_is_still_told_not_to_commit_a_report() {
    for folders in [json!({}), json!({ "documents": "none" })] {
        let (w, id) = start("claude", folders);
        let said = given(&w, &id);
        assert!(said.contains(NO_REPORT) && said.contains("do not commit one, in no folder"), "{said}");
    }
    // Nothing is refused of a task that works in your own checkout: it is told so too.
    let (_w, id) = start("claude", json!({ "documents": ["docs"] }));
    let mut t = task(&id);
    t.del("worktree");
    assert!(rules(&t).contains(NO_REPORT));
}

#[test]
fn legacy_optional_setting_still_gives_the_required_motifs_and_eta() {
    let w = world();
    let said = rules(&task(&w.add("Add a page")));
    assert!(said.contains(WAIT) && said.contains(CHOICE) && said.contains("--state working --eta"), "{said}");
}

#[test]
fn required_names_the_motifs_and_the_form_of_a_choice() {
    let w = world();
    let id = w.add("Add a page");
    require();
    let said = rules(&task(&id));
    assert!(said.contains(WAIT), "{said}");
    assert!(said.contains(" report proj/1 --choix --question \"<question>\" --option \"<the option you take>\" --pourquoi \"<why>\" --preuve \"<proof>\" [--commit <sha>]"), "{said}");
    assert!(said.contains("Choix: proj/1#<n>"), "{said}");
    assert!(said.contains("--kind other with --motif message-tiers"), "{said}");
    assert!(said.contains("Do not end with a question otherwise."), "{said}");
}

#[test]
fn the_command_the_required_line_gives_is_taken_and_so_is_the_choice() {
    let w = world();
    require();
    let id = started(&w);
    in_pane(&w, &task(&id).at("link").t("pane"));
    ok(&["report", &id, "--choix", "--question", "Which page?", "--option", "the first", "--pourquoi", "shorter", "--preuve", "npm test"]);
    // Its next choice is the second: the rules say so when they are given again.
    let said = rules(&task(&id));
    assert!(said.contains("<n> is 2 for your next choice"), "{said}");
    ok(&["report", &id, "--state", "blocked", "--motif", "client", "--msg", "Need the client's logo", "--question", "May I continue?", "--suggest", "Yes, continue.", "--pourquoi", "The work is ready for a decision."]);
    in_pane(&w, "");
}

/// Never the human for another task's approval (docs/who-speaks.md).
const APPROVAL: &str = "When your work waits for the approval of another task";
#[test]
fn under_approve_coordinator_yes_an_agent_takes_another_tasks_approval_to_the_coordinator_not_to_the_human() {
    let w = world();
    let id = w.add("Add a page");
    assert!(!rules(&task(&id)).contains(APPROVAL), "as before without the setting");
    in_pane_none();
    ok(&["set", "approve.coordinator", "yes"]);
    let said = rules(&task(&id));
    let line = said.lines().find(|l| l.contains(APPROVAL)).unwrap_or_else(|| panic!("{said}"));
    for part in ["never ask the human", " coordinator --project <that task's repo> tell \"", "--kind other", " delegate proj/1 --after <that task>"] { assert!(line.contains(part), "{part}: {line}"); }
    // An agent of a task autopilot added may only report: it is given no command it is refused.
    sw::store::tasks::patch(&id, |t| { t.put("autopilot", json!({ "coordinator": "project:proj" })); }).unwrap();
    let said = rules(&task(&id));
    let line = said.lines().find(|l| l.contains(APPROVAL)).unwrap_or_else(|| panic!("{said}"));
    assert!(line.contains("never ask the human") && line.contains("--kind other") && !line.contains(" tell ") && !line.contains("--after"), "{line}");
}
/// What the rule says the coordinator can do for it: the task that waits for someone else is put after the other one.
#[test]
fn a_task_that_stopped_waiting_on_another_is_delegated_again_after_it() {
    let w = world();
    let other = w.add("The other");
    let id = started(&w);
    in_pane(&w, &task(&id).at("link").t("pane"));
    ok(&["report", &id, "--state", "blocked", "--motif", "message-tiers", "--kind", "other", "--msg", "Waits for the approval of the other", "--question", "Wait for it?", "--suggest", "Yes.", "--pourquoi", "The coordinator decides."]);
    in_pane(&w, "");
    assert_eq!((task(&id).s("stage"), task(&id).s("kind")), ("asks", "other"), "{}", json!(task(&id)));
    ok(&["delegate", &id, "--after", &other]);
    assert_eq!(task(&id).s("stage"), "after", "{}", json!(task(&id)));
}

#[test]
fn a_chat_only_task_gets_the_same_blocked_report_form() {
    let w = world();
    let id = w.add("Talk");
    sw::store::tasks::patch(&id, |t| { t.put("settings", json!({ "chat.only": true })); }).unwrap();
    require();
    let said = rules(&task(&id));
    assert!(said.contains(WAIT), "{said}");
}

#[test]
fn the_short_rules_that_follow_a_prompt_say_the_motif_when_one_is_required() {
    let w = world();
    let id = w.add("Add a page");
    let mut t = task(&id);
    t.put("agent", "opencode"); // no launch flag for standing rules
    let tail = || sw::flow::send::prompt_tail(&t);
    assert!(tail().contains("report proj/1 --state blocked --motif <regle-metier|acces|message-tiers|outil-en-panne|choix-code-local|test-local> --question") && tail().contains("--suggest") && tail().contains("--pourquoi") && tail().contains("--state working --eta"), "{}", tail());
    require();
    assert!(tail().contains("report proj/1 --state blocked --motif <regle-metier|acces|message-tiers|outil-en-panne|choix-code-local|test-local> --question") && tail().contains("--suggest") && tail().contains("--pourquoi") && tail().contains("--state working --eta"), "{}", tail());
}
