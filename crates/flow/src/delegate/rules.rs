//! What an agent is told: the board's fixed rules for a task, and its first prompt. How "I am waiting" and "I am
//! finished" are told apart: by the report command alone (`blocked`, `ready`, `dropped`).
use crate::actions::{choices::form_of_any, committed_report, motifs};
use crate::agents::adapter::{has_guards, has_standing};
use crate::agents::installed::hook_usable;
use crate::agents::start::{own_words, role_of};
use crate::board_rule::agent_board_rule;
use crate::chat_only as c;
use crate::flow::{send::shim, task::note_file};
use crate::json::*;
use crate::plan;
use crate::research as r;
use crate::store::keys::{repo_keys, say_id};
use crate::store::settings::lookup::work;
use crate::store::settings::values::command_of;

/// The work stays in this task: it is never handed on to another task or agent on the board. Its program's own helpers
/// are another matter: told only "never hand it to anyone else", Claude and Codex refused subagents even when the task
/// asked for them (HP-53, docs/agents.md).
pub const OWN_WORK_RULE: &str = "Do this task's work in this folder, and do not hand it on to another task or agent on the work board. Your program's own helpers (subagents, and skills that use them) are yours to use, as they would be outside the board: also whenever the task or a skill asks for them.";
pub const WAIT_RULE: &str = "That command is the only way to say that you are waiting, and it holds for one stop: run it every time you stop for the human's answer, also for each question of an interview or a consultation and also when you ran it before. Their answer arrives as your next message, and then you carry on. Never run it to put off the review of finished work. The last of your reports (ready or blocked) is the one that counts: if you go on working after one, report again before you stop.";
/// No waiting in the shell: the board wakes an agent when what it waits for happens. Claude Code's agents also have
/// the guard that refuses it (agents/wait_guard.rs); the others have this rule alone. A guarded agent is not
/// told of `sleep`, which the guard refuses; a job wait and a loop with no sleep are not refused, so it is told of those.
pub const NO_POLL_RULE: &str = "Never wait for something with sleep, a polling loop or a job wait: when nothing is left to do but wait, end your turn (with the report that fits). The board wakes you when what you wait for happens: a message from the human, a task you wait for done.";
/// How an agent says that its work is finished: the one report that starts the finish line (flow/ready.rs).
pub fn ready_rule(id: &str) -> String { format!("When your work is finished, run this and then stop: {} report {id} --state ready --msg \"<a one-line summary of what you did>\". Only that report sends the work to be checked, reviewed and merged; a stop without it starts nothing, whatever your last message or your closing note says.", shim().display()) }
/// How an agent says that its work ends with nothing for a human to do (actions/dropped.rs): no check, no review.
pub fn dropped_rule(id: &str) -> String { format!("When the work ends with nothing for a human to do (not reproduced, not a defect, a decision already tracked elsewhere, no request), run this instead and then stop: {} report {id} --state dropped --msg \"<the reason, in one line>\". Nothing is checked, reviewed or merged, and nothing is closed: the task waits for the human under needs you with that reason, and only they (or a coordinator) end it. It is final: no other report follows it; a later message from the human starts it again.", shim().display()) }
/// How an agent says that it waits for the human, for a third party, or for its own result.
fn wait_rule(t: &Obj, chat: bool) -> String {
    let (cmd, id) = (shim().display().to_string(), t.s("id"));
    let flag = motifs::flag();
    let choice = form_of_any(t);
    let flags = crate::actions::blocked::FLAGS;
    let instructions = crate::actions::blocked::INSTRUCTIONS;
    let recommendation = crate::actions::blocked::RECOMMENDATION_RULE;
    format!("If you cannot continue without the human, run: {cmd} report {id} --state blocked {flag} --msg \"<context, optional>\" {flags}. {instructions} {recommendation} Use --kind other with --motif message-tiers when you are already waiting for someone else. A choice you take yourself is noted with: {cmd} {choice}. It is no stop. For a result you can check yourself, run {cmd} report {id} --state working --eta <minutes> and end your turn. The board wakes you at that time.{}", if chat { "" } else { " Do not end with a question otherwise." })
}
/// The board's own rules are fixed. Your own words for the worker (`worker.instructions`) come after them.
pub fn rules(t: &Obj) -> String { rules_as(t, hook_usable(t.s("agent"))) }
/// `hooked`: its program is started with its launch hooks. What the guards among them refuse (a `sleep`, writing in the board's own folder) is then not said; a program without them has the rule alone.
pub fn rules_as(t: &Obj, hooked: bool) -> String {
    let guarded = hooked && has_guards(t.s("agent"));
    let research = r::is_research(t);
    let chat = c::is_chat(t); // a conversation: it changes nothing, and a finished answer rests (chat_only.rs)
    let planner = plan::planner(t); // a planner of its own builds nothing: it has the plan's rule, and none about the work
    let w = work(Some(t));
    let check = command_of(w.at("check.command"));
    let words = role_of("worker", &|n| w.at(n).clone()).instructions;
    let tree = if planner { String::new() } else if t.b("worktree") && chat { c::chat_tree(t) } else if t.b("worktree") && research { r::research_tree(t) } else if t.b("worktree") {
        format!("You are in your own git worktree on branch {}; the human's checkout is elsewhere and untouched. Commit your work on this branch with clear messages. Do not push, merge into the human's branch or switch branches yourself (you may bring the base branch into your own branch to resolve a conflict). When you finish, the board runs the repo's check and opens the pull request.", t.s("branch"))
    } else { String::new() };
    let lines: Vec<String> = vec![
        if planner { plan::planner_rule(t) } else { OWN_WORK_RULE.into() },
        if plan::open(t) && !planner { plan::plan_rule(t) } else { String::new() },
        if chat && !planner { c::chat_rule(t) } else if research && !planner { r::research_rule(t) } else { String::new() },
        tree,
        if planner { crate::temp::rule(t) } else { format!("{} {}", crate::temp::rule(t), crate::temp::STOP_RULE) },
        if !check.is_empty() && !research && !chat && !planner { format!("Your work only counts as done when this passes: {check}") } else { String::new() },
        if planner { String::new() } else if chat { c::CHAT_STOP.into() } else { "Do not stop until the work is finished and you have checked that it works. End with a short summary of what you did.".into() },
        if chat { String::new() } else { ready_rule(t.s("id")) },
        if chat || planner || crate::store::attempts::is_attempt_id(t.s("id")) { String::new() } else { dropped_rule(t.s("id")) },
        wait_rule(t, chat),
        if chat { c::CHAT_WAIT.into() } else { WAIT_RULE.into() },
        if guarded { NO_POLL_RULE.replacen("sleep, ", "", 1) } else { NO_POLL_RULE.into() },
        if chat { "Work that should be done (a follow-up, a bug you come across) you suggest in words in your answer: do not do it and do not add it as a task. Nothing else is done with it.".into() } else {
        format!("If you come across unrelated work that should be done (a bug elsewhere, a follow-up), do not do it and do not add it as a task: mention it in a short \"Also noticed\" list at the end of your closing note{}, one line each with the file it is in, and carry on. Nothing else is done with it. There is no command for suggesting a task any more: where this task's description asks for \"suggestions on this task\", that list is what it gets.", if research { " and of your report" } else { " (and of your report, if you write one)" }) },
        agent_board_rule(guarded),
        crate::finish::approve_refused::agent_rule(t),
        crate::automations::told::automation_rule(t),
        crate::autopilot::allow::told(t),
        if chat { String::new() } else { r::report_rule(t, &committed_report::folders_for(t)) },
        format!("Before you stop, also write {} to {} (the board's own folder for this task, not the folder you work in). It is the board's fallback when it cannot read your last message{}.", if chat { "your last message to the human" } else { "your closing summary (or your question to the human)" }, note_file(t).display(), if chat || planner || research { "" } else { ", and the description, line for line, of the pull request it opens" }),
    ];
    let short = say_id(t.s("id"), &repo_keys());
    let also = if short != t.s("id") { format!("; the human also calls it {short}, and every command takes that name too") } else { String::new() };
    format!("Rules for this task (its id on the work board is {}{also}):\n{}{}", t.s("id"),
        lines.iter().filter(|l| !l.is_empty()).map(|l| format!("- {l}")).collect::<Vec<_>>().join("\n"),
        if words.is_empty() { String::new() } else { format!("\n\n{}", own_words(&words)) })
}
/// An agent that goes on in the conversation it had, on a task that was research only and is not now (or the other way
/// round): it is told so, with the rules as they are from here on.
pub fn turned_words(t: &Obj) -> String {
    if !t.b("researchTurned") && !t.b("chatTurned") { return String::new(); }
    let chat = c::is_chat(t);
    format!("{}. These rules replace the ones you were given.\n\n{}", if chat { "This task is chat only from now on: a conversation that ends when the human says" } else if t.b("chatTurned") { "This task is no longer chat only" } else if r::is_research(t) { "This task is research only from now on" } else { "This task is no longer research only: its result is a change to the repo, as for any task" }, rules_as(t, t.b("hooked")))
}
/// Every worker's first prompt starts with one line naming the task and the role: it is how a conversation file is
/// matched to its task for an agent kind that names its own sessions.
pub fn task_line(t: &Obj) -> String { task_line_as(t, if plan::planner(t) { "planner" } else { "agent" }, 0) }
pub fn task_line_as(t: &Obj, role: &str, round: i64) -> String {
    let id = if role == "agent" && t.b("as") { t.s("as") } else { t.s("id") };
    format!("Work board task {id}, role: {role}{}.", if round > 0 { format!(", round {round}") } else { String::new() })
}
/// With a launch flag for standing rules the rules stay in force for the whole session and are not repeated here.
pub fn first_prompt(t: &Obj) -> String {
    let standing = has_standing(t.s("agent"));
    [task_line(t), t.t("title"), t.t("description"), crate::after::handed::words(t), if plan::open(t) { plan::FIRST.to_string() } else { plan::handed(t) }, if standing { String::new() } else { rules(t) }]
        .into_iter().filter(|s| !s.is_empty()).collect::<Vec<_>>().join("\n\n")
}
