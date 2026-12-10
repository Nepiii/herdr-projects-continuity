//! The files of the board's own folder that its rules give an agent to write: the guard of that folder lets it write
//! these and nothing else there (agents/board_guard.rs).
use crate::attempts::compare::compare_dir;
use crate::flow::task::{note_file, review_dir};
use crate::json::*;
use crate::plan;
use crate::research::report_folder;
use crate::store::tasks::Task;
use std::path::PathBuf;

pub fn trusted(t: &Task, role: &str) -> Vec<PathBuf> {
    // Its own temporary folder, and the worktree it works in: either may be kept in the board's folder.
    let mut v = vec![crate::temp::of(t)];
    if t.b("worktree") { v.push(PathBuf::from(t.s("worktree"))); }
    if role == "reviewer" {
        v.push(review_dir(t)); // its verdict and its evidence
        // One that compares attempts: its answer, and the report it writes from theirs.
        if t.b("comparing") { v.extend([compare_dir(t), report_folder(t)]); }
        return v;
    }
    v.extend([note_file(t), report_folder(t)]);
    if plan::open(t) { v.push(plan::plan_folder(t)); }
    v
}
