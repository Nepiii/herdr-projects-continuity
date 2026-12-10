# The document a task delivers

```sh
herdr-projects add "Build it" --plan docs/prd.md               # a file of the repo
herdr-projects add "Propose it" --plan /home/me/prd.md --proposition
```

- `--plan <path>` names the document that says what the task is to deliver. A path that is not there is refused, and
  nothing is added. It is not the plan an agent writes before it builds ([a plan first](plan.md)).
- A relative path is a file of the task's repo, as committed where its branch starts, never a symbolic link.
- An absolute path to such a file, in your checkout or in a worktree of the repo, is kept as that file (through a
  symbolic link: its target). A tracked file that is not committed where the branch starts is refused. Any other file
  is read on this machine's disk.
- The board keeps the document's fingerprint (SHA-1 of its whole text). A file of the repo is read at the verified head
  of the task's branch, not in your checkout.
- `--proposition` marks a task as a proposition. A task [`--after`](after.md) a proposition is its build.
- `details` says all this (`taskPlan`, `proposition`, `build`). Without `--plan`, `taskPlan.says` is
  `plan : description de la PR` once there is a pull request, `plan : description de la tâche` before.
- With `--on`, the path is one on that machine; one on an older version adds nothing and says to update it.
