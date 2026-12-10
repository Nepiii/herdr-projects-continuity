//! The repo's own preparation of a worktree (`workspace.setup`, `npm ci` and the like): run in a fresh worktree before
//! its agent starts (jobs.rs), and in one `reopen` makes again (reopen_done.rs). A launcher in front of the agent's
//! program may refuse a checkout that lacks what the setup installs.
use crate::json::*;
use crate::runner::{sh, ShOut};
use crate::store::settings::{lookup::setting, values::command_of};
use crate::store::tasks::Task;
use std::path::Path;

/// The setup command for the task, or "" when there is none.
pub fn command(t: &Task) -> String { command_of(&setting("workspace.setup", Some(t))) }
/// Run `cmd` in `folder`, the task's worktree, with the names it is told the task by. `alive` ends it early.
pub fn run(t: &Task, cmd: &str, folder: &Path, root: &Path, alive: Option<&dyn Fn() -> bool>) -> ShOut {
    let env = vec![("HERDR_PROJECTS_ID".to_string(), t.t("id")), ("HERDR_PROJECTS_WORKTREE".into(), folder.display().to_string()), ("HERDR_PROJECTS_REPO".into(), root.display().to_string())];
    sh(cmd, folder, &env, 15.0, alive, None, None)
}
