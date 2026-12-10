//! The after-merge step (`merge.then`, docs/merge-then.md): commands the repo's own file names, run after a task merged
//! and after the check on main, on the merge's commit, in a clean worktree of their own. A task whose work touches the
//! step's paths is not done at the merge: it stands in stage `aftermerge` until the step says what it is, from the
//! table of exit codes. One part per file in then/: whether a merge owes the step and the stage it lands in, the run and
//! its proof, what its outcome makes of the task, and running it again (`merge-then <id>`, and after another task's step
//! of the repo passed).
pub mod again;
pub mod decide;
pub mod outcome;
pub mod run;

use crate::json::*;

/// The stage of a merged task whose after-merge step has not said done yet.
pub const STAGE: &str = "aftermerge";
/// Its work merged: done, or waiting for its after-merge step. Its clean-up runs in both.
pub fn merged(t: &Obj) -> bool { t.s("stage") == "done" || t.s("stage") == STAGE }
