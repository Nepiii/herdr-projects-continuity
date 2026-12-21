//! What the pieces share: reading herdr's view of a task, and sending text to its agent. One area per file.
pub mod chat;
pub mod dialog;
pub mod git;
pub mod handled_turn;
pub mod live;
pub mod pane_owner;
pub mod ready;
pub mod requests;
pub mod send;
pub mod sidebar;
pub mod sidebar_entry;
pub mod sidebar_stage;
pub mod sidebar_waits;
pub mod spaces;
pub mod tabs;
pub mod talk;
pub mod task;
