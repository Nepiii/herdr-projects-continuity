# The check on main after a merge

After each merge the board runs `check.command`, as the merged commit's own `.herdr-projects.json` has it, on the commit
the merge made, in a clean worktree of its own (`data/main-checks/<repo>`, set up as a task's: `workspace.include`,
`workspace.setup`, `workspace.teardown`), and removes that worktree.

- Green: nothing is said.
- Red: `board.notify` gets one line in `HERDR_PROJECTS_TITLE`, with the repo, the commit and the `git revert <commit>`
  that undoes it (`-m 1` after it for a merge commit, every commit of a rebase, which of a pull request's GitHub says; where it does not, the line says so). `HERDR_PROJECTS_EVENT` is `main rouge`,
  or the name of the branch it landed on (`develop rouge`). The board undoes nothing
  and the task stays done.
- Skipped: it counts as passed, and the task's line says so and why ([below](#when-it-is-skipped)).
- Not run (the commit is not known, is not a whole commit id or cannot be fetched, the worktree or the setup failed, no check is set and something in the commit's `.herdr-projects.json` cannot be read): `main non contrôlé`, with
  why. It is never taken for green.

The task is free meanwhile, the merge line too: other tasks merge while it runs. A repo's checks on main go one at a
time. What a red check or setup printed is in the task's `runner.log`. A repo with no `check.command` has no such check. With `board.notify` at
`bell` or `none` nothing is told.

What became of it is kept on the task, `mainCheck` in its `task.json`: the `commit`, the `result` (`green`, `red`, `skipped`
or `not run`), `at`, and `ms`, how long `check.command` ran, in milliseconds (without its turn nor the setup; `null`
when it did not run).

## When it is skipped

The check on main is not run again on what the board has just checked. It is skipped when all three hold:

1. the merge's commit has the very files (the git tree) the task's last full check passed on;
2. main, right before the merge, is the commit that check had taken in;
3. `check.command`, as the merged commit has it, is the command that check ran.

It then counts as passed: `merge.then` runs, also under `mainRed: stop`, and the tasks queued after it start. The task's
line ends with `check on main skipped: same files, same main and same command as the check that had just passed`.

Anything else, or anything the board cannot tell, runs it as ever:

- the last check was the [shorter one](shorter-checks.md) (`check.again`), or it changed files of the repo;
- the merge was approved with `--anyway`, also [over the board's failed check](approve-over-check.md);
- the merge was made by another process of the board than the one that ran the check. What a check proved is kept only
  in the memory of the process that ran it, never read back from a file, as an agent could write one. So it is skipped
  for a task that merges by itself (`merge.by itself`) or that is checked again after your yes because main had moved.
  It runs for a task approved after its check ended, for a merge that waited for GitHub's checks or was made on
  GitHub, and when the board's process stopped in between.

A skipped check tells nothing. It takes back no `main rouge` told before: the board keeps no such alert open, and the task
whose merge was red keeps `red` in its `mainCheck`.
