# The keeper at rest

The keeper (the board's background process, `herdr-projects keeper-work`) ticks once a second: it looks at every task's
and every coordinator's pane and at their saved conversations. With nothing changing, a tick costs almost nothing:

- **One list per tick.** The panes and agents a tick looks at come from one `herdr pane list` and one `herdr agent list`,
  not one `herdr pane get` or `herdr agent get` per pane (`crates/core/src/herdr/seen.rs`). A command that may change
  something makes the next look list again, and a list is never used past a second.
- **A conversation is read again only when it changed.** An agent's saved conversation (Claude Code, Codex and pi keep
  them as files of up to tens of megabytes) is read again only when its size or date changed, and then only what was
  added since (`crates/core/src/agents/tail_kept.rs`).
- **The board's own files are read again only when they changed.** A coordinator's state, the settings and a task's file, read many
  times in each tick, are kept from one tick to the next while their size and dates stay the same (`crates/core/src/store/kept_json.rs`).
- **A coordinator's messages are judged once.** Whether a message asks you for an action of the board (the guard under
  `approve.coordinator yes`) is kept by message, not worked out again each time its last messages are shown
  (`crates/flow/src/coordinator/ask_guard.rs`).
- **Nothing new, nothing written.** A coordinator's state and a task's file are written only when they changed; herdr's
  reading of a task's agent, unchanged, keeps its time (`last.at`), and a coordinator's autopilot notes that its board
  still looks (`lookedAt`) once a minute, not at each tick.

Measured on 09/12/2026 before this, with seven coordinators and a dozen tasks: 88 % of a core, 3.4 MB read a second,
and a dozen herdr commands started a second. The test `keeper_update::idle` checks that a tick with nothing changed reads
no conversation again, asks herdr nothing pane by pane and writes neither a coordinator's state nor a task again.
