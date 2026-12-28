# A yes over the board's own failed check

The board's check (`check.command`) can fail for a reason outside the work, such as a machine too loaded for the
tests' delays. When GitHub's checks pass on the same commit, the work can merge all the same:

```
herdr-projects approve <id> --anyway --why "<your reason>"
```

It is Jean's to give, or a coordinator's under `approve.coordinator yes` ([who speaks](who-speaks.md)), also in an
[autopilot](autopilot.md) turn for a task of its own machine. Nothing else starts such a merge, and
the board never runs a failed check again in the hope that it passes.

## What it needs

The task was stopped by a failure of that check, and all of this holds. The refusal says the first thing missing.

1. **The pull request** is open, GitHub says it has no conflict, no change is asked for on it, and it stands at the
   task's commit, or at one that lacks only the board's own merges of main (without a conflict), not pushed because the
   check failed on them. The worktree holds nothing uncommitted.
2. **GitHub's checks** on the pull request's commit are read again at the moment of the yes, also with `merge.checks none`: one at
   least passed, and every one listed, required by the branch or expected of a workflow is through and green. None,
   one still running or one that cannot be read is a refusal. A check that fails for a reason outside the work is left
   out only by its name (`merge.ignoreChecks`, [GitHub's checks](how-work-gets-done.md#githubs-checks-must-pass-first)).
3. **The review** passed on that commit, or on one that differs from it only by merges of main without a conflict.
4. **The reason** is given.
5. **A risky task** keeps all its rules. A coordinator's yes needs its [risk review](risk-review.md) passed at `high`
   on that very commit; risks not handled, or a point of Jean's own, are not passed over by `--anyway` here.

Any other failure (a review, a conflict, a refused push, a setup) stays refused.

## What happens then

- The check is not run again, and the review stands.
- Main is merged in first when it moved. The new commit is pushed, and it merges only once GitHub's checks are green
  on it. Its row says that it waits for them.
- The yes covers that commit and the board's own merges of main. Other work on the branch, or a conflict with main that
  had to be resolved, ends it: the check runs again and the task waits for another yes. A commit someone else pushed to
  the pull request is neither merged nor overwritten.
- A merge that fails after the yes leaves the task waiting for its approval. Its check still never passed, so it takes
  the same yes again; `retry` carries on the one given, for the same commit.
- After the merge the [check on main](main-check.md) always runs.

## What is kept

The reason and the names of the failed tests are on the task (`overCheck` in `herdr-projects details`, with the commit, who
said yes and when), on its line once merged, and in the body of the commit GitHub makes (a rebase makes none). A
coordinator's yes is also in `coordinatorApprovals` and told to `board.notify`. The names are read from the check's
output: cargo, go, pytest, TAP, node, jest and vitest. Where it names none, that is said.
