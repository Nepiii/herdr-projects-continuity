//! Delegating: a herdr worktree workspace, the repo's setup, then the agent in its root pane with the first prompt. A
//! delegated task is one herdr worktree workspace with its agent pane in it; herdr does the running. One part per file
//! in delegate/: where a worktree starts, the rules and the first prompt, what it may write in the board's folder, starting the program, the jobs, and reopening a finished task in its conversation.
pub mod codex_guard;
pub mod config_lock;
pub mod fresh;
pub mod from;
pub mod jobs;
pub mod launch;
pub mod reopen_done;
pub mod rules;
pub mod setup;
pub mod trusted;
pub mod worktree;
pub use jobs::{delegate_job, reopen, restart_job};
pub use launch::{agent_name, launch_extras, resumable, start_agent, start_agent_as};
pub use rules::{first_prompt, rules, task_line, turned_words, WAIT_RULE};
