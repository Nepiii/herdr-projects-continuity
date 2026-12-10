//! Codex's calls in their order of asking, with the refused ones: only a direct call's, whose answer Codex writes
//! itself. A script's (`exec`) is in none: what a script caught is written down nowhere, and the error it ended on is
//! written the same when the script threw those words itself. Neither is guessed at.
use super::Call;
use crate::agents::read_turn::when;
use crate::json::*;
use std::collections::{HashMap, HashSet};

/// Are these words of Codex those of a refusal? Only their shape is read: what was refused is the call they answer.
fn refuses(s: &str) -> bool {
    s.starts_with("Command blocked by PreToolUse hook: ") || s.starts_with("Tool call blocked by PreToolUse hook: ") || (s.starts_with("exec_command failed") && s.contains("Rejected(") && s.contains("` rejected: "))
}
/// What a recorded call asked for: a shell tool's command where that is a text, else its whole input as it is.
fn command(p: &Value) -> String {
    if p.s("type") == "custom_tool_call" { return p.t("input"); }
    let args = p.t("arguments");
    let shell = serde_json::from_str::<Value>(&args).ok().filter(|_| SHELL.contains(&p.s("name"))).and_then(|a| ["cmd", "command"].iter().find_map(|k| a.at(k).as_str().map(String::from)));
    shell.unwrap_or(args)
}
const SHELL: [&str; 4] = ["exec_command", "shell", "shell_command", "local_shell"];
fn acts(p: &Value) -> bool {
    let t = p.s("name");
    // Nothing typed to a command that runs: only a look at what it gives.
    if t == "write_stdin" { return serde_json::from_str::<Value>(p.s("arguments")).map(|a| a.b("chars")).unwrap_or(true); }
    SHELL.contains(&t) || ["apply_patch", "spawn_agent"].contains(&t) || t.starts_with("mcp__") || p.s("namespace").starts_with("mcp__")
}
/// What ran, as it was written down when it ended: its kind, and all of what was asked for.
fn ran(p: &Value) -> Option<(String, String)> {
    let i = p.at("item");
    match i.s("type") {
        "CommandExecution" if i.s("source") != "user_shell" => Some(("CommandExecution".into(), i.at("command").to_string())),
        "FileChange" => Some(("FileChange".into(), i.at("changes").to_string())),
        "McpToolCall" => Some((format!("mcp__{}__{}", i.s("server"), i.s("tool")), i.at("arguments").to_string())),
        _ => None,
    }
}
pub fn calls(rows: &[Value]) -> Vec<Call> {
    let mut direct: HashMap<String, usize> = HashMap::new(); // a call: its place in `out`
    let (mut turn, mut turns): (String, Vec<(usize, i64)>) = Default::default(); // where and when each turn began
    let mut out: Vec<Call> = vec![];
    let mut done: HashSet<String> = HashSet::new(); // direct calls that ran, as an item of theirs says
    let times: Vec<i64> = rows.iter().map(|r| when(r.at("timestamp"))).collect();
    for (n, e) in rows.iter().enumerate() {
        let (p, at) = (e.at("payload"), e.t("timestamp"));
        match p.s("type") {
            "task_started" => { turn = format!("#{n}"); turns.push((n, times[n])); }
            "function_call" | "custom_tool_call" if ["exec", "wait"].contains(&p.s("name")) => {}
            "function_call" | "custom_tool_call" => {
                let id = p.t("call_id");
                direct.insert(id.clone(), out.len());
                out.push(Call { id, at, outcome: "no answer", tool: p.t("name"), command: command(p), acts: acts(p), turn: turn.clone(), asked: n, answered: usize::MAX, ..Default::default() });
            }
            "function_call_output" | "custom_tool_call_output" => {
                let Some(c) = direct.get(p.s("call_id")).map(|k| &mut out[*k]) else { continue };
                c.answered = n;
                c.over = times[n];
                let said = match p.at("output") { Value::Array(a) => a.first().map(|x| x.t("text")).unwrap_or_default(), o => text(o) };
                // A call that ran was not refused, whatever it gave back; one that failed to start did not run.
                if !done.contains(&c.id) && refuses(&said) { c.outcome = "refused"; c.why = said; c.at = at; }
                else if !said.starts_with("exec_command failed") { c.outcome = "ran"; }
            }
            "item_completed" => if let Some((tool, command)) = ran(p) {
                let id = p.at("item").t("id");
                let began = p.b("started_at_ms").then(|| p.i("started_at_ms"));
                if let Some(k) = direct.get(&id) { let c = &mut out[*k]; c.outcome = "ran"; c.why.clear(); c.acts = true; if let Some(b) = began { c.began = began; c.at = crate::clock::iso(b); c.answered = n; } done.insert(id); continue; }
                // A script's has no call of its own: only when it started says what it followed.
                let started = began.unwrap_or(times[n]);
                out.push(Call { id, at: crate::clock::iso(started), outcome: "ran", tool, command, acts: true, own: true, began, answered: n, ..Default::default() });
            },
            _ => {}
        }
    }
    for c in &mut out { c.ends = turns.iter().find(|t| t.0 > c.asked && t.1 > 0).map(|t| t.1).unwrap_or(i64::MAX); }
    out
}
