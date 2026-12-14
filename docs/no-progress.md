# An agent that works with no progress

**A task whose agent is at work, and that for 45 minutes changed no file in its worktree, made no commit and gave no
report, moves to needs you.** Its row says `Working, no progress for 46m: no file changed, no commit, no report`. Its
agent goes on: nothing is typed to it, nothing stops it, nothing is cut off. There is no hard limit on time or tokens
(`limit.time` and `limit.tokens` stay `none`); this only tells you.

- **What counts as progress**: a file that changed in the task's worktree (a new one, one written again, one removed;
  what git ignores, such as `target/` or `node_modules/`, does not count), a page written in its own report folder
  ([research](research.md)), a commit, a report of its agent (`report --state …`), a turn set going (your reply, a
  review sent back), and its going back to work after a rest.
- **Never measured**: a [chat-only task](chat.md), whose agent talks with you, and a task shown from another machine.
- **How it is measured**: the keeper looks at each working task's worktree at most once a minute (its `HEAD`, and each
  file `git status` lists, and of its report folder, with its size and time of change; git takes no lock for it). Time the machine slept starts the 45 minutes again.
- **When it is said**: only while Herdr shows the agent at work. An agent at rest with no report is the other case,
  `At rest, no report · stuck for 1h` after `board.stuckAfter` ([waiting for you](waiting-for-you.md#a-stop-with-no-report)).
- **The first progress takes the row back** to working by itself.
- **`board.noProgressAfter`** sets the 45 minutes (`30m`, `2h`), or `none` for never ([settings](settings.md)).

## The same command failing again and again

A Claude Code agent whose Bash command fails 3 times in a row the same way in one conversation (the same command, the
same `Exit code N`) reads, next to the third error: `Cette commande a échoué 3 fois de suite de la même façon (Exit code
1) : change d'approche ou signale-toi bloqué (…)`. The command is not refused and the agent is not stopped: it decides.
A success of that command, or a failure with another exit code, starts the count again; it is said again at the sixth.
This is the agent's own PostToolUseFailure hook (the one of the [guard against waiting](how-work-gets-done.md) and the measured
wait), so it is for Claude Code only; Codex, pi and OpenCode have no such hook here.

The reviews have their own limit on repeated work: a finding the reviewer marks as repeated asks for a property test,
then a change of structure, then stops the task for a reduced scope or a question ([the gate](gate.md)).
