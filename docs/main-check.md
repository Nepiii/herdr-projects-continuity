# The check on main after a merge

After each merge the board runs `check.command`, as the merged commit's own `.herdr-projects.json` has it, on the commit
the merge made, in a clean worktree of its own (`data/main-checks/<repo>`, set up as a task's: `workspace.include`,
`workspace.setup`, `workspace.teardown`), and removes that worktree.

- Green: nothing is said.
- Red: `board.notify` gets one line in `HERDR_PROJECTS_TITLE`, with the repo, the commit and the `git revert <commit>`
  that undoes it (`-m 1` after it for a merge commit, every commit of a rebase, which of a pull request's GitHub says; where it does not, the line says so). `HERDR_PROJECTS_EVENT` is `main rouge`,
  or the name of the branch it landed on (`develop rouge`). The board undoes nothing
  and the task stays done.
- Not run (the commit is not known, is not a whole commit id or cannot be fetched, the worktree or the setup failed, no check is set and something in the commit's `.herdr-projects.json` cannot be read): `main non contrôlé`, with
  why. It is never taken for green.

The task is free meanwhile, the merge line too: other tasks merge while it runs. A repo's checks on main go one at a
time. What a red check or setup printed is in the task's `runner.log`. A repo with no `check.command` has no such check. With `board.notify` at
`bell` or `none` nothing is told.
