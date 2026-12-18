# A new conversation for a task

**When a task's agent cannot go on in its own conversation, the board starts it in a new one**: same worktree, same
branch, same settings. Seen with Claude Code: `claude --resume <id>` ended at once, before it read what the board typed,
on every retry; the conversation file ended with bookkeeping entries and no message, and `claude` started normally
outside it.

## Asking for it

- `herdr-projects retry <id> --fresh`: the task's agent is started again in a new conversation. A program still in its
  pane is ended first. Not for a task that is done, queued or never had an agent (delegate it), nor for one that is
  merging or waits for GitHub's automatic merge (reply to its agent to cancel that first). An approval to merge given
  for the old work is taken back: the new work asks for it again.
- `herdr-projects delegate <id> --fresh`: the same for a task you delegate again (stopped, failed).

The task forgets its conversation (`session`); the next start makes a new one, never `--resume`.

## What the new conversation is told first

1. The task as at its first start: its line, title, description and rules.
2. Where the work stands: the branch's commits since it started, what is not committed, its pull request, its last
   review, its last failure (not the "not started" one), and the agent's last message.
3. What waits: the text the old conversation never took, then anything else waiting for it. With nothing waiting, it is
   told to continue from the state of the branch. When a new conversation's own first message is never taken either,
   what it handed on goes to the next one, never the old first message itself.

## By itself

When a resume ends before it took its text (the task says **Not started**, the program ended), the board counts it on
that conversation. The second time in a row on the same conversation, it starts the agent in a new one at once, as
`retry --fresh` does. A text the agent takes, or a new conversation, starts the count again. A first start that ends
so is no resume and is not counted.

## Where it shows

`herdr-projects details <id>` has `freshStart`: when, why (asked for, or the conversation that ended twice), whether
the board did it by itself, the old conversation's id, and the failure it passed on. The row says
`Starting the agent again in a new conversation` until the agent is up.

Code: `crates/flow/src/delegate/fresh.rs` (the mark, the first message, the count), `crates/flow/src/actions/fresh.rs`
(`retry --fresh`), `crates/flow/src/submit.rs` (where a program that ended is seen).
