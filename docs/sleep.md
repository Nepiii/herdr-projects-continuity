# Sleeping agents: `agents.sleepAfter`

**An agent with nothing to do is closed, and opened again when something talks to it.** An agent that waits holds its
memory all the same (about 400 MB for `claude`), and with twenty agents on one machine the idle ones are most of it.

## When an agent goes to sleep

A task's agent sleeps when all of this holds:

- The task waits: its agent asked you something or reported a wait of any kind (`report --state blocked`, `--kind
  other` included), a chat-only task is at rest or waits for your answer, or it waits for your yes to merge its work or to
  its plan. (A plan written by another program, in a tab of its own beside the agent, keeps both awake.)
- Its agent has been at rest (Herdr says idle or done, and nothing changed in its terminal) for `agents.sleepAfter`,
  60 minutes unless you set it. `none` turns sleeping off.
- Nothing else runs in its space, by the same rules as the clean-up of a done task ([when a task is
  done](how-work-gets-done.md#when-a-task-is-done)): no command beside the agent but its own helpers (its MCP servers),
  and nothing at work in another of its panes.
- Its conversation can be opened again (its program has a "Reopened by" in [agents](agents.md), and the conversation
  is saved), and nothing of the board's runs for it or waits to be sent to it. An attempt, and a task with a reviewer
  beside it, never sleeps.

Right before its space closes, its agent is looked at once more: a turn or a command that started meanwhile keeps it
awake. Then its space closes, which ends the agent. Its worktree, its branch and its saved conversation stay. Its row still
says what it waits for, and since when its agent sleeps: `Which format? · asleep since 14:02`.

A task delegated again to go on after other tasks (`--after`) keeps the agent of its round before while it waits:
that agent sleeps too, and the end of the tasks it waits for wakes it in the same conversation. A task queued after
others before it ever started has no agent to sleep ([one task after another](after.md)).

## What wakes it

Anything that would talk to its agent opens it again first, in the same worktree and the same conversation
(`claude --resume <id>`), and hands it what it was going to be told:

- your reply, from the board, the web board or `herdr-projects tell` (which the Watcher's replies use too);
- `Ctrl+Y` (the answer it suggests) and `Ctrl+L` (yes, to a question or to its plan, which it then builds);
- a review sent back, a conflict with main to fix, a failed check: the board's own turns, with their counters as for an
  agent that never slept;
- going into the task.

Its program is let draw its screen before the text goes in, and what its agent reports from then on (a new question, a
wait) stands. If its program does not start, it stays asleep as it was and nothing counts as sent: the same text can
be sent again once the cause is fixed.

Approving its merge needs no agent: the merge runs, and the done task is cleaned up as usual.

## A review while it sleeps

An approved task may be reviewed again before it merges: main moved, and the branch was brought up to date. The review,
the fidelity QA and the [risk review](risk-review.md) need no agent either. For each, the board opens a space on the
task's worktree, with the reviewer in a tab of its own, and closes that space again after it. The agent sleeps on, and
its row still says since when.

- The same is done for a task whose space was closed by hand, or is gone after herdr restarted.
- An agent woken meanwhile takes that space as its own: only the reviewer's tab closes. A space in which something of
  yours runs stays open too, until the task's clean-up.
- When herdr cannot open the space, the review fails with herdr's own reason.

## Why 60 minutes

The provider's prompt cache keeps a conversation for about an hour. After that, the next turn reads the whole
conversation again whether the agent was kept alive or not, so opening it again then costs about the same as keeping
it, and frees its memory meanwhile.
