//! The guard of the board's own folder: a Claude Code agent's call that would write in it is refused before it runs,
//! but for the files its rules give it (its closing note, its report folder, its temporary folder, a reviewer's review
//! folder …). A shell command is judged by the files it writes (board_guard/run.rs), in the same PreToolUse hook as the
//! guard against waiting (`wait-guard`, wait_guard.rs): the launch settings hand it the folders (`--board`) and the
//! files (`--trust`). Edit, Write and NotebookEdit are refused by `deny` rules of those settings (board_guard/rules.rs),
//! which hold with `--dangerously-skip-permissions`. Codex runs the same guard in a hook of its own (`board-guard`), also
//! before a patch of its edit tool (board_guard/patch.rs). Reading is never refused, and a command it cannot read passes; nor does
//! `mkdir -p` of its own task's folder when that folder is there (writers.rs): it makes nothing.
pub mod launch;
pub mod lex;
pub mod patch;
pub mod place;
pub mod rules;
pub mod run;
pub mod writers;
use crate::json::*;
use crate::store::files::{absolute, config_dir, data_dir, home_dir, reports_dir, NOTE};
use crate::util::shq;
use std::path::{Path, PathBuf};

/// The tools the hook runs before: those that run a shell command.
pub const MATCHER: &str = "Bash|Monitor";

/// What is guarded: the board's folders, and the files and folders in them this agent may write.
/// `patches`: Codex's `apply_patch`, its tool or a command, is read too.
pub struct Guard { roots: Vec<PathBuf>, trusted: Vec<PathBuf>, own: Vec<String>, pub patches: bool }
impl Guard {
    pub fn new(roots: &[PathBuf], trusted: &[PathBuf]) -> Guard {
        // Its own task's folder, as it was handed: the folder of its closing note.
        let own = trusted.iter().filter(|t| t.file_name().is_some_and(|n| n == NOTE)).filter_map(|t| t.parent()).map(|d| d.display().to_string()).collect();
        let roots: Vec<PathBuf> = roots.iter().map(|p| place::real(p)).collect();
        // Only what is inside a guarded folder: a trusted folder that holds the board (a home folder) opens nothing.
        let trusted = trusted.iter().map(|p| place::real(p)).filter(|p| roots.iter().any(|r| p.starts_with(r))).collect();
        Guard { roots, trusted, own, patches: false }
    }
    /// As the hook is started: `--board <folder>` and `--trust <path>`, each as often as needed.
    pub fn from_args(args: &[String]) -> Guard {
        let of = |flag: &str| args.windows(2).filter(|w| w[0] == flag).map(|w| PathBuf::from(&w[1])).collect::<Vec<_>>();
        Guard::new(&of("--board"), &of("--trust"))
    }
    pub fn holds(&self, p: &Path) -> bool { self.roots.iter().any(|r| p.starts_with(r)) }
    /// May this file not be written? `p` is an absolute path.
    pub fn forbidden(&self, p: &Path) -> bool { let p = place::real(p); self.holds(&p) && !self.trusted.iter().any(|t| p.starts_with(t)) }
    /// Is this word, byte for byte, the absolute path of its own task's folder (a `/` at its end or not), and is that
    /// folder there? Nothing in it is followed or made plain: `..` or a link never names it.
    pub fn own_task_folder(&self, word: &str) -> bool {
        let w = word.strip_suffix('/').unwrap_or(word);
        self.own.iter().any(|d| d == w) && Path::new(w).is_dir()
    }
    fn words(&self, p: &Path) -> String {
        let own = self.trusted.iter().map(|t| t.display().to_string()).collect::<Vec<_>>().join(", ");
        format!("Refused: {} is in the board's own folder, which changes only through the board's commands.{} Reading it is allowed.", p.display(), if own.is_empty() { String::new() } else { format!(" In that folder you may write only: {own}.") })
    }
}
/// The board's folders as they are here.
pub fn roots() -> Vec<PathBuf> {
    let home = absolute(&home_dir());
    let parts = [data_dir(), config_dir(), reports_dir()].map(|p| absolute(&p)).into_iter().filter(|p| !p.starts_with(&home)).collect::<Vec<_>>();
    [vec![home.clone()], parts].concat()
}
/// The arguments the hook is started with: the board's folders, and this agent's own files.
pub fn hook_words(trusted: &[PathBuf]) -> String {
    let one = |flag: &str, p: &Path| format!(" {flag} {}", shq(&p.display().to_string()));
    roots().iter().map(|p| one("--board", p)).chain(trusted.iter().map(|p| one("--trust", &absolute(p)))).collect()
}
/// The launch settings' rules for the tools that write a file.
pub fn deny_rules(trusted: &[PathBuf]) -> Vec<String> { rules::deny(&roots(), &trusted.iter().map(|p| absolute(p)).collect::<Vec<_>>()) }
/// The deny for this tool call, if it is refused.
pub fn decision(input: &Value, guard: &Guard) -> Option<Value> { decision_in(input, guard, &|k| std::env::var(k).ok()) }
/// The same, with the environment the shell command would run in.
pub fn decision_in(input: &Value, guard: &Guard, env: &dyn Fn(&str) -> Option<String>) -> Option<Value> {
    if guard.roots.is_empty() { return None; }
    let patch = guard.patches && input.s("tool_name") == "apply_patch"; // Codex's edit tool
    if !patch && !matches!(input.s("tool_name"), "Bash" | "Monitor") { return None; }
    let cwd = Some(input.s("cwd")).filter(|c| !c.is_empty()).map(PathBuf::from);
    let command = input.at("tool_input").s("command");
    let hit = if patch { patch::first_forbidden(command, cwd.as_deref(), guard) } else { run::first_forbidden(command, cwd, guard, env) }?;
    Some(json!({ "hookSpecificOutput": { "hookEventName": "PreToolUse", "permissionDecision": "deny", "permissionDecisionReason": guard.words(&hit) } }))
}
