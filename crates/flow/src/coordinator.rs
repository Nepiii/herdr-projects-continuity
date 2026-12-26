//! The Coordinator: the agent behind the box at the bottom of the board. One long-lived, ordinary herdr agent per herdr
//! session, in a tab of its own ("Coordinator") in the home space, started with the same arguments as any working agent.
//! What you type in the box is typed into that one conversation; it is kept across board openings, and resumed when the
//! program exited or herdr restarted. Its state is one file beside the tasks. Nothing here blocks the board: `send`,
//! `restart`, `fresh`, `stop` and `open` only write the request down and start the detached job (`pump`). One area per file.
pub mod announce;
pub mod aim;
pub mod arrive;
pub mod ask_guard;
pub mod brief;
pub mod business_use;
pub mod co;
pub mod described;
pub mod ended;
pub mod far;
pub mod held;
pub mod jeans_own;
pub mod look;
pub mod look_live;
pub mod object;
pub mod place;
pub mod pump;
pub mod requests;
pub mod rules;
pub mod rules_autopilot;
pub mod rules_news;
pub mod rules_place;
pub mod rules_yes;
pub mod sidebar;
pub mod state;
pub mod task_news;
pub mod which;
pub mod who;
