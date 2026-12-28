# Taking over a pull request

```sh
herdr-projects add --from-pr 42 [--repo my-repo] [--plan docs/prd.md]
```

An open pull request that was opened outside the board becomes a task on its own branch: no new branch, no new pull
request. It starts at once at the finish line: the repo's setup and check, the review, the [class of risk](risk.md), the
[fidelity QA](qa.md), then the merge at the very head they saw. Its title and description are the pull request's. You are
asked only where any other task would ask you: a risky one, or `merge.by you`.

- **No agent starts on it** but for work sent back (a proven finding, a red check, feedback on the pull
  request). That agent works in the task's worktree, on the pull request's branch, and its correction goes through again.
- **`--plan`** is as for any task ([the document](task-document.md)). Without it the QA holds the pull request's
  description, and a repo that declares the amounts or third parties makes it risky.
- **A commit pushed to it meanwhile** is taken in, checked, reviewed and held to the QA again (for information). A yes is for the
  exact head it was given to: after any new commit, main merged in too, you are asked again. The board sends its branch only onto the head it last saw there. Commits taken off the
  pull request (rewound, rewritten, branch deleted) are never put back: the task stops and says so, and
  `fix <id>` hands it to an agent. One that does not merge with an agent's correction stops the
  task, with nothing lost and nothing merged.
- A conflict with main waits for you while no agent has started on it: `tell` starts one. Told before its start, an agent starts on it at once
  with your words.
- Comments written before the board first looks at it are no feedback.

Nothing is added, with the reason, when:

- it is no number, GitHub does not know it, or its answer lacks something;
- it does not merge into `main`, its own branch is `main` or origin's default branch, or origin does not say which that
  is (looked at again right before its branch is sent: the board never writes on it);
- it is closed, merged, or comes from a fork, or origin does not hold its head;
- the repo is not the board's: it has no `.herdr-projects.json` at its root, or no origin;
- its branch is checked out somewhere (the refusal gives the command that frees it and leaves its files as they are:
  `git -C <folder> switch --detach`), or has commits here not pushed;
- the plan cannot be read, or another option than `--repo` and `--plan` is given;
- a coordinator's autopilot asks.

Nothing else is added to the board by a refusal. `attempts.by` and `plan.approve` do not apply to its start.
