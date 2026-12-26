//! herdr: the program the board runs on. Its own colour code (palette.rs, taken from herdr's source), running its
//! command line (cli.rs, api.rs), where that program is when PATH lacks it (find.rs), a start tried again until its
//! shell is at its prompt (shell_ready.rs), an agent's start line never typed twice (typed_start.rs), its socket (socket.rs), which of its sessions run (sessions.rs), which processes in a pane are an agent's own
//! helpers (procs.rs; one that talks on a socket and writes nothing out: quiet_helper.rs), what is at work in a pane, in words (busy.rs), and what
//! its agent launched there, to end at a stop (launched.rs), and what its completion_seq says of an agent's turns
//! (turns.rs), and what one tick of the board saw of its panes and agents, from one list of each (seen.rs).
pub mod api;
pub mod busy;
pub mod cli;
pub mod find;
pub mod keys;
pub mod launched;
pub mod palette;
pub mod procs;
pub mod quiet_helper;
pub mod seen;
pub mod sessions;
pub mod shell_ready;
pub mod socket;
pub mod turns;
pub mod typed_start;
pub use api::Herdr;
pub use cli::HerdrError;
