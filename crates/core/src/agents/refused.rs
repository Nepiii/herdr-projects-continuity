//! The refused calls of a saved conversation, and the commands that followed each in its turn: what a guard, a hook or a `deny` rule
//! stopped (the shapes are recorded in tests/fixtures/refusals). The whole conversation is read, and those of the
//! helpers it started. Claude Code marks a refusal beside the call's result (`permissionDecision`), so words quoted in
//! an output are never one; its own refusal of a long sleep, made before any hook, has no mark and is known by how its
//! result starts. Codex has the text a refused call gives back, and of a script nothing that
//! proves one (refused/codex.rs). pi and the others have no guard before a call.
pub mod codex;
use super::adapter::transcript;
use super::read_turn::{find_file, when};
use crate::json::*;
use std::collections::{HashMap, HashSet};
use std::io::BufRead;
use std::path::{Path, PathBuf};

/// `id` names the call for good. `at`, its place in the journal: when it started where that is written down, else when it
/// was asked for; a refusal's is its answer. `command`: what it asked for, whole. `acts`: it runs something or writes a file, and is
/// no look at what another one gives (an empty poll). `outcome`: refused, ran, or no answer (no result, or stopped by
/// something else). `turn`: the turn it was made in, which `ends` then. `asked`, `answered`: the rows of
/// the conversation; `over`: when it was answered; `began`: when it started, where that is written down. `own`: it has no
/// call of its own (a script made it): only `began` places it.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Call { pub id: String, pub at: String, pub outcome: &'static str, pub tool: String, pub command: String, pub why: String, pub acts: bool, pub turn: String, pub asked: usize, pub answered: usize, pub over: i64, pub began: Option<i64>, pub ends: i64, pub own: bool }
/// A conversation that was read: its name, the outcome of each of its calls by id, and those of the journal.
pub struct Read { pub name: String, pub outcomes: HashMap<String, &'static str>, pub calls: Vec<Call> }

fn lines(file: &Path, words: &[&str]) -> std::io::Result<Vec<Value>> {
    let mut r = std::io::BufReader::new(std::fs::File::open(file)?);
    let (mut out, mut buf) = (vec![], vec![]);
    while r.read_until(b'\n', &mut buf)? > 0 {
        let l = String::from_utf8_lossy(&buf);
        if words.iter().any(|w| l.contains(w)) { out.extend(serde_json::from_str::<Value>(&l).ok()); }
        drop(l);
        buf.clear();
    }
    Ok(out)
}
fn words_of(c: &Value) -> String { match c { Value::String(s) => s.clone(), Value::Array(a) => a.iter().map(|x| x.t("text")).collect(), _ => String::new() } }
/// Does this call of Claude Code run something or write a file? Reading between a refusal and the next try does not
/// hide that try.
fn acts(tool: &str) -> bool { matches!(tool, "Bash" | "Monitor" | "Write" | "Edit" | "MultiEdit" | "NotebookEdit" | "WebFetch" | "Agent" | "Task") || tool.starts_with("mcp__") }
/// What Claude Code's call asked for: its shell command, else its whole input.
fn asked_for(tool: &str, input: &Value) -> String { input.at("command").as_str().filter(|_| ["Bash", "Monitor"].contains(&tool)).map(String::from).unwrap_or_else(|| input.to_string()) }

/// What Claude Code says of a result: was the call refused by a hook or a rule?
fn claude_refused(e: &Value, r: &Value) -> bool {
    let d = e.at("permissionDecision");
    if d.s("decision") == "reject" && e.s("toolDenialKind") != "user-rejected" {
        let code = d.s("reasonCode");
        return if code.is_empty() { ["hook", "rule", "subcommandResults"].contains(&d.s("reasonType")) } else { code.starts_with("hook:") || code.starts_with("rule:") };
    }
    let said = words_of(r.at("content"));
    d.is_null() && r.b("is_error") && said.starts_with("<tool_use_error>Blocked: ") && said.contains("sleep")
}
fn claude_calls(file: &Path) -> std::io::Result<Vec<Call>> {
    let (mut out, mut turn): (Vec<Call>, String) = Default::default();
    for (n, e) in lines(file, &["\"tool_use\"", "\"tool_result\"", "\"user\""])?.iter().enumerate() {
        // The turn is the prompt's: its id, else (older versions) where it is.
        if e.s("type") == "user" {
            let prompt = !e.b("isMeta") && !e.at("message").arr("content").iter().any(|x| x.s("type") == "tool_result");
            if e.b("promptId") { turn = e.t("promptId"); } else if prompt { turn = format!("#{n}"); }
        }
        for x in e.at("message").arr("content") {
            if e.s("type") == "assistant" && x.s("type") == "tool_use" {
                out.push(Call { id: x.t("id"), at: e.t("timestamp"), outcome: "no answer", tool: x.t("name"), command: asked_for(x.s("name"), x.at("input")), acts: acts(x.s("name")), turn: turn.clone(), asked: n, answered: usize::MAX, ..Default::default() });
            } else if e.s("type") == "user" && x.s("type") == "tool_result" {
                let Some(c) = out.iter_mut().rev().find(|c| c.id == x.s("tool_use_id")) else { continue };
                c.answered = n;
                if claude_refused(e, x) { c.outcome = "refused"; c.at = e.t("timestamp"); c.why = words_of(x.at("content")); }
                else if e.at("permissionDecision").s("decision") != "reject" && !e.b("toolDenialKind") { c.outcome = "ran"; }
            }
        }
    }
    Ok(out)
}
/// The conversations of the helpers this one started.
fn helpers(kind: &str, file: &Path) -> Vec<PathBuf> {
    match kind {
        "claude" => find_file(&file.with_extension("").join("subagents"), &|n| n.ends_with(".jsonl"), 3),
        "codex" => {
            let mut ids: Vec<String> = vec![];
            for e in lines(file, &["SubAgentActivity"]).unwrap_or_default() { let i = e.at("payload").at("item"); if i.s("type") == "SubAgentActivity" && i.b("agent_thread_id") && i.s("kind") == "started" && !ids.contains(&i.t("agent_thread_id")) { ids.push(i.t("agent_thread_id")); } }
            ids.iter().filter_map(|id| transcript("codex", id, Path::new(""))).collect()
        }
        _ => vec![],
    }
}
/// Did `f` follow the refusal `c`, in its turn? It was asked for after the answer, or it started after it. In doubt (the same
/// moment, or no start written down, and not over before) it did: one too many rather than one left out.
fn follows(f: &Call, c: &Call) -> bool {
    let turn = if f.own { f.began.is_none_or(|b| b <= c.ends) } else { f.turn == c.turn };
    turn && ((!f.own && f.asked > c.answered) || f.began.map(|b| b >= c.over).unwrap_or(f.answered > c.answered))
}
/// The refused calls of one conversation, and every command that followed one, in their order.
fn kept(calls: &[Call]) -> Vec<Call> {
    let mut out: Vec<Call> = calls.iter().filter(|f| f.outcome == "refused" || (f.acts && calls.iter().any(|c| c.outcome == "refused" && follows(f, c)))).cloned().collect();
    // At one moment, the row decides.
    out.sort_by_key(|c| (when(&json!(c.at)), if c.outcome == "refused" || c.began.is_some() { c.answered } else { c.asked }));
    out
}
/// What a conversation and those of its helpers say; one that cannot be read is left out.
pub fn refusals(kind: &str, file: &Path) -> Vec<Read> {
    let read: fn(&Path) -> std::io::Result<Vec<Call>> = match kind { "claude" => claude_calls, "codex" => |f| Ok(codex::calls(&lines(f, &["call_output\"", "\"item_completed\"", "\"function_call\"", "\"custom_tool_call\"", "\"task_started\""])?)), _ => return vec![] };
    let (mut todo, mut seen, mut told, mut out) = (vec![file.to_path_buf()], HashSet::new(), HashSet::new(), vec![]);
    while let Some(f) = todo.pop() {
        if !seen.insert(f.clone()) { continue; }
        todo.extend(helpers(kind, &f));
        let Ok(all) = read(&f) else { continue };
        // A conversation that carries another's beginning along tells the same calls again.
        let calls = kept(&all).into_iter().filter(|c| told.insert(c.id.clone())).collect();
        out.push(Read { name: f.file_stem().map(|s| s.to_string_lossy().into_owned()).unwrap_or_default(), outcomes: all.into_iter().map(|c| (c.id, c.outcome)).collect(), calls });
    }
    out
}
