# The system banner

**One cause that stops many tasks is said once, on top of the board, not on every row under "needs you".** The banner
is the board's first lines, one per incident, on the terminal board and on the web Board. With no incident there is no
banner, and the board is as it always was.

```
 Claude: weekly limit · back at 22:00 · 4 tasks stopped, they continue then
 vm-yew: boite-releve.service failed · failing since 10/11 08:10
```

With every machine shown, the banner holds every machine's incidents; with one machine shown, that machine's. Each
machine's own program decides what its rows are; the board that shows them only puts the lines together.

## A usage limit

When a provider's usage limit stops an agent (Claude Code's `You've hit your weekly limit · resets 10pm
(Europe/Paris)`, Codex's `You've hit your usage limit … try again at 3:45 PM`), the task:

- goes to a group of its own, **stopped by a usage limit**, under "waiting on others": it is not counted in **Needs
  you**, and `board.notify` does not tell you of it as one more task (a weekly limit is told once, below);
- says on its row which limit stopped it and when it goes on: `Stopped by Claude's weekly limit · continues after
  22:00`;
- is counted with every other task the same limit stopped, on every machine shown, in one banner line: the provider,
  the limit, when it is back, and how many tasks it stopped.

The reset time is read from the stop message the board already keeps (the error only, never what the agent said
itself), in the time zone the message names (`resets 10pm (Europe/Paris)`, read from the system's zone files), or with
none named in that of the machine the agent ran on: `10pm`, `7:20pm`, `Nov 13, 10pm`, `Thu 22:00`, `try again in 2
hours`. A message the board cannot read, or a zone this machine does not know, says so (`its reset time was not said`)
and nothing is guessed: that task waits for you, and holds back no other.

### Told once

When it is a subscription's weekly limit, [`board.notify`](settings.md) tells you once for each reset, whatever the number of
tasks: the bell rings, or the command runs with `HERDR_PROJECTS_EVENT` = `quota atteint`, an empty `HERDR_PROJECTS_ID`
and one line in `HERDR_PROJECTS_TITLE` (`quota hebdomadaire Claude atteint, reset le 11/11 22:00 (Paris) ; tâches
arrêtées : PRJ-8, DEMO-25`). It goes out five minutes after the first task stopped (or at the reset, when that is sooner), with all that stopped by then;
one that stops later on the same reset is on the board only, as is a stop whose message says no reset the board can read.
A new reset is told again.

### After the reset

With `limits.continue auto` (the default), once the limit has reset the board carries the tasks on by itself, on the
machine that owns them (the keeper, or an open board there). Its herdr sessions take turns as one: the next task is
chosen among all of them, and told by the pass of its own session:

- **one at a time, oldest stop first.** The next one goes only once the one before is seen at work again, or stopped
  again;
- **a task that hits the limit again holds the others back**: the limit was not really back, and the banner now says
  the new reset (`back at Thu 22:00`). The latest reset among the tasks of one limit is when the limit is back;
- **each agent is told first to look where its work stands**: "You were stopped by your provider's usage limit (Claude:
  weekly limit), not by anything you did. The limit has reset. Before you repeat anything that reaches outside your
  working folder (a push, a pull request, a comment, a message, a deploy), check where things stand: your working
  folder, its git history, and GitHub (the task's branch and its pull request). Some of it may already be done. Then
  carry on with the task where you left off."

A stop more than eight days old is not carried on by itself (no usage limit lasts longer than a week): it stays in its
group and waits for you.

With `limits.continue you`, they wait: the banner says `they wait for your ctrl+l`. `Ctrl+L` (or `herdr-projects retry
<id>`) on one of them carries it on at once, with the same note; also before the reset, as on any task.

This is the provider's limit, not the board's own `limit.time` and `limit.tokens`: those are your caps on one task, and a
task stopped at one waits for you under "needs you" ([limits](limits.md)).

No usage gauge is shown before a limit is hit: none of what the board reads says how much of a limit is used (see
below).

## A task waiting on one that stopped

A task queued after another (`--after`, [one task after another](after.md)) whose task failed or was stopped waits on
that task, not on you: `waits on DEMO-16 (stopped: limit)`, in **waiting on others**, nobody told. Once that task is
carried on, it waits as before, and starts by itself once that one is done. A task it waits for that was removed or
archived without being done is still yours to decide, under **needs you**.

## Health checks

`health.checks` holds commands of yours, separated by commas, that the keeper runs on its machine at most every 15
minutes, each in a job of its own and stopped after a minute. One that keeps failing (an exit code other than 0) for
more than an hour is a banner line with its machine's name and the first line it printed, until it passes again. The
board comes with none.

```sh
herdr-projects set health.checks "systemctl is-system-running --quiet"
herdr-projects set health.checks "systemctl is-active boite-releve.service, test -d /mnt/backup"
```

A command is failing only by its exit code: 0 is healthy. `systemctl is-active <unit>` fits (0 while it runs; else
non-zero, and it prints `failed` or `inactive`, which the line shows after the command:
`vm-yew: systemctl is-active boite-releve.service: failed · failing since 10/11 08:10`). `systemctl is-failed` is the
other way round (0 when the unit **has** failed): not that one. `systemctl --failed --no-legend --quiet` exits 0 even
when units have failed: to be told of them, make the command fail when it prints something, as
`sh -c 'out=$(systemctl --failed --no-legend --plain); [ -z "$out" ] || { echo "$out"; exit 1; }'` (a command that
holds a comma goes in a script of its own).

What each command last did is kept in the board's data folder (`health.json`); a machine that shows another machine's
board is sent that machine's failing checks with its tasks.

## A terminal gone

`The agent's terminal is gone` is no dead end: `Ctrl+R` starts its agent again in its conversation (a new terminal in
its workspace, or its worktree opened again), `Ctrl+L` finishes it as it is, with what its agent said last, as a stuck
"At rest, no report" row. The hint line says both.

## Details

- No usage share is read: Claude Code's conversation file holds the reset of a limit (`apiErrorParams.rate_limit_info`,
  `resetsAt`, `seven_day`) only once the limit is hit, and nothing the board reads holds the share used before that.
- `crates/flow/src/limits/usage.rs`: which stop is a usage limit, and its reset; `limits/usage_tick.rs`: carrying on;
  `limits/quota_told.rs`: the weekly limit told;
  `actions/usage.rs`: the note; `health.rs`: the checks; `shown/banner.rs`: the words; `board/view/banner.rs`: the
  lines on the board.
- Tests: `tests/limits/usage.rs`, `tests/limits/quota_told.rs`, `tests/after/held.rs`, `tests/board_needs/banner.rs`.
