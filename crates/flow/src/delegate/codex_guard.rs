//! The hook that guards the board's own folder from Codex (`board-guard`): a human puts it in Codex's hooks and approves
//! it once on a machine (docs/codex-guard.md), and Codex then runs it before each shell command and each patch, whatever
//! its access. The task and whose files are asked are read as it runs: the program's environment names the task, its
//! pane the reviewer. A Codex that works on no task is let alone.
use super::trusted::trusted;
use crate::agents::board_guard::{decision_in, roots, Guard};
use crate::json::*;
use crate::store::tasks::get;

pub fn hook_main() -> i32 {
    use std::io::Read;
    if std::env::var("HERDR_PROJECTS_ID").is_err() { return 0; }
    let mut buf = String::new();
    let _ = std::io::stdin().take(4 << 20).read_to_string(&mut buf);
    let Ok(input) = serde_json::from_str::<Value>(&buf) else { return 0 };
    if let Some(d) = decision(&input, &|k| std::env::var(k).ok()) { println!("{d}"); }
    0
}
/// The deny for this call, if it is refused. `env`: the environment the program was started in.
pub fn decision(input: &Value, env: &dyn Fn(&str) -> Option<String>) -> Option<Value> {
    let id = env("HERDR_PROJECTS_ID").filter(|v| !v.is_empty())?;
    let own = get(&id).map(|t| {
        let reviewer = t.at("link").at("reviewer").t("pane");
        trusted(&t, if !reviewer.is_empty() && env("HERDR_PANE_ID").as_deref() == Some(reviewer.as_str()) { "reviewer" } else { "agent" })
    });
    let mut guard = Guard::new(&roots(), &own.unwrap_or_default());
    guard.patches = true;
    decision_in(input, &guard, env)
}
