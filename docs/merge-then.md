# After the merge: `merge.then`

**A repo can name commands that run after one of its tasks merged, and the task is done only once they pass.** A
migration is the case it was made for: its pull request merges, the step applies it, and the code that needs it, queued
`--after` that task, starts only then.

It is set in the repo's own `.herdr-projects.json`, and only there, so a change to it goes through a pull request, its
review and its checks. `set`, `unset` and a task's own settings refuse it, whoever asks.

```json
{
  "merge.then": {
    "commands": ["sudo migration appliquer my-app \"$HERDR_PROJECTS_COMMIT\""],
    "paths": ["drizzle", "db/migrations"],
    "codes": { "0": "done", "10": "agent", "11": "notify", "12": "wait" },
    "mainRed": "run",
    "timeout": "30m"
  }
}
```

| Part | What it is |
|---|---|
| `commands` | run one after the other; the next runs only once the one before gave `done` |
| `paths` | files or folders: the step runs only for a task whose work touches one of them. None named: every merge |
| `codes` | what each exit code gives. 0 is `done` and any other code `notify`, unless it says otherwise |
| `mainRed` | `run` (by default): a red [check on main](main-check.md) does not hold the step, as that check tells you itself. `stop`: it holds it, and the task fails without running it |
| `timeout` | how long one command may run (`30m` by default); a command stopped at it gives `notify` |

## When it runs

After the merge and after [the check on main](main-check.md), on the commit the merge made, in a clean worktree of the
board's own (`data/merge-then/<repo>`, with `workspace.include`, without `workspace.setup`), removed afterwards. A
repo's steps run one at a time. Each command has in its environment `HERDR_PROJECTS_ID`, `HERDR_PROJECTS_COMMIT`,
`HERDR_PROJECTS_WORKTREE` and `HERDR_PROJECTS_REPO` (your checkout).

Meanwhile the task is merged but not done: its row says `Merged · after-merge step to run`, and a task queued after it
waits. Its work's space is cleaned up as after any merge.

A task whose work touches none of the paths is done at the merge, as ever, and runs nothing.

**In doubt, the step is never skipped.** A task is done only once its step ran and gave `done`, or once the merge
commit, here in the clone, shows there is none to run (its file names no step, or the work touches none of its paths,
as git names them in their own bytes, accents included). A merge commit missing from the clone even after a fetch, a
`.herdr-projects.json` that cannot be read there (not JSON, not an object, a `merge.then` that is not one): the task
waits for you under the motif `irreversible`, with the reason, and is never done. A repo whose file cannot be read at
all is held so even when it never named a step, as nothing can show it did not. A file that is there but empty or blank is no
missing file: it holds the task too. A merge commit that cannot be fetched is proven needless only by both sides of
the merge being here, the task's merged head and main, each with a readable file that names no step; otherwise the
task waits, and so do the tasks queued after it.

## What each outcome does

| Outcome | The task |
|---|---|
| `done` | done; the tasks queued after it start, and the repo's other tasks whose step failed or waits run theirs again |
| `agent` | failed, and nobody is told: its output goes back to the task's agent, in a new round on top of main, as a red check's does. That round's merge runs the step again; one that lands nothing runs it again too. Past `review.rounds` sends, it is `notify` |
| `notify` | failed; `board.notify` is told (`HERDR_PROJECTS_EVENT` `failed`), with the exit code, the last line printed, the proof and the command to run it again |
| `wait` | waits for your OK under the motif `irreversible`, set by the board; its row and `board.notify` (`needs you`) say the last line the command printed, on standard error first: the command for you to run |

## The proof

Each run is kept under the task, `artifacts/merge-then/<n>/` in its board folder: each command's standard output
(`1.stdout`, its receipt when it prints one) and the rest of its output (`1.stderr`), and `proof.json` (repo, task,
commit, run, why it ran, result, and for each command its exit code, outcome and files). Its path is the task's
`mergeThen.proof`.

## Running it again

`herdr-projects merge-then <id>` runs again the step of a task whose step failed or waits for your OK (or whose run was
cut off), on the same merge commit. It never runs beside the check on main: while that check has not handed over, it is refused
(one that stopped with its process is started again, and hands over as ever). Run again, a step under `mainRed: stop`
asks the check on main again first, and runs only once it passes. One task's step runs once at a time: the repo's turn is held from a run
to its result written, its receipt included, and a run that waited for it finds that result and does nothing, so
there is one proof for each run. You or any agent may run it, once the cause is fixed or once you ran the command it
waited for. It also runs by itself, for every such task of the repo, the oldest merge first, each time a step of the
repo gives `done`: a run of that kind changes the task only when it gives `done`, and tells nobody. Nothing starts a
count again.

## Why it is so

- Its name, `merge.then`, sits with the other `merge.*` settings, and `merge-then <id>` is the one command that runs it again.
- A code the table does not name, a command stopped at its time or a merge commit not known is never done: it is told to you (`notify`), as a migration whose result is not known must not let the code after it go.
- `agent` starts a new round of the task with the output: its work's space was cleaned up at the merge, and the fix is a new change on top of main, as after a red check, at most `review.rounds` times; then it is yours.
- A red check on main runs the step all the same by default, as that check tells you itself; `mainRed: stop` holds it.
- Run again, it runs on the task's own merge commit, never on a newer commit of main, where a command such as a migration's could find nothing of this task's to do and give done.
- What `wait` tells you is the last line the command printed, standard error first: the board knows nothing of the command itself.
- The proof is kept under the task, in the board's own folder: the board writes into no other program's folder.
- Its worktree takes `workspace.include` but runs no `workspace.setup`: a step such as a migration's reads its own copy of the repo, and a setup (an install) would only make each merge slower.
- A run by itself after another task's step changes the task only to done and tells nobody: the same failure is not sent to the agent nor told to you a second time.
- A round sent back that lands nothing runs the step again rather than being done: done stays what the step says.
- A `merge.then` the file names but that cannot be read fails the step and tells you: it is never taken for no step.
- No `set`, `unset` nor task setting changes it, yours included: a change to it goes through a pull request, so nothing takes the step away unseen.
- The clean-up of the task's space runs at the merge, as before, while the step runs: its agent is not kept waiting, and a round sent back starts fresh.
