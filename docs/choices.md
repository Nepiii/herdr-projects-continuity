# A choice an agent takes by itself

A question its agent can settle does not stop a task. The agent takes the option it recommends, notes it on the task,
and goes on in the same turn:

```sh
herdr-projects report proj/12 --choix --question "Rewrite example EX4?" --option "yes" \
  --pourquoi "EX4 contradicts rule 3" --preuve "npm test: 12 passed" --commit 4f2a91c
```

This is no state: the task keeps its stage, and nobody is asked. Only the task's own agent may note one. All four texts
are needed, and nothing else goes with `--choix`. When a [blocked report](waiting-for-you.md#the-motif-of-a-wait) lacks
a valid motif, the refusal gives this form, with the line its commit needs.

Each choice gets a number on its task (1, 2, 3 …) and shows in the task panel: the question and the option beside the
list; full screen also why, the proof, the commit (`sans commit` without one), and `To confirm`, which the agent cannot set
and which is empty (`not set`) for now.

## One commit per choice

A choice that changes files is in a commit of its own. The commit's message ends with a line that names the task and the
choice's number, as a git trailer: in its last paragraph, beside lines such as `Co-Authored-By`. A blank line between it
and those lines is fine, as long as every paragraph after it is made of such lines only.

```
Rewrite example EX4

Choix: proj/12#1
Co-Authored-By: …
```

So `git revert <commit>` on the branch undoes that choice alone. The task's short key (`Choix: PRJ-12#1`) does as well,
in any letter case (`choix: prj-12#1`): what counts is the task the line names, not how it is written. The board's
messages give both forms.

At `report --state ready`, the board refuses the branch, and says what to do, when

- a choice of this branch was reported with a commit, and the branch does not have that very commit, with the choice's
  line (amended or rebased since, it is another commit);
- two commits of the branch carry its line, unless the others are the very same change as the one reported (an amended
  commit, and the first one brought back by a `git merge -s ours`);
- the commit that carries it has two such lines, is a merge, or changes no file.

A refused `ready` takes back one reported before it and stops a finish under way: nothing is finished until a `ready` is accepted. An agent that
rewrote a choice's commit reports the choice again, with the new commit: that replaces the choice the commit's line
names, under its number, never a new one. A report with no commit, or with a commit that names no choice, and the same
question and option as a choice of the branch (letter case and spaces aside) is that choice again too. Another choice of
the branch that was that same choice (reported with the same commit, or with a commit whose line names it) goes. To undo a choice, revert its commit and leave it
there. A choice noted with a commit after a `ready` takes that `ready` back too.

A new round of a task keeps the choices of the last and asks for no commit of theirs. The choices of a chosen
[attempt](attempts.md) become the task's, numbered on from those it had.

A task [queued after](after.md) one with a choice still waits for its merge; every other task goes on.

## The choices to reread

A choice holds nothing up: you reread it when you like. `herdr-projects choix` lists those of this machine that you have not
reread, the oldest first, each with its task and its number, the question, the option taken, why, and its commit. Done and
archived tasks keep theirs in the list. A choice to be confirmed (`To confirm: yes`) is not in it.

```sh
herdr-projects choix                 # --json gives the same as a list
herdr-projects choix ok PRJ-12 1     # choice 1 of PRJ-12 is fine
herdr-projects choix corriger PRJ-12 1 "Keep EX4: rule 3 is about the annex only"
```

`ok` takes the choice out of the list and is kept on the task, with who gave it (`coordinator` when a coordinator passed it on
for you) and when: the task panel, full screen, says it under `Reread`. A task's agent or reviewer cannot give an answer, nor a
coordinator in an autopilot turn or a turn an agent started. A choice nobody answers stays in the list, and is never taken as
confirmed. One its agent reports again (its commit was rewritten) is to reread again; the answer it had is kept.

`corriger` takes it out as well, and is kept with your words. What it does depends on the task:

- **Open**: your words, the choice and its commit go to its agent as your message, as with `tell` (a `ready`, or your yes to
  merge, no longer stands). A task that is queued or starting has them in its inbox.
- **Finished** (done, or archived): a new task of the same repo is added and delegated, with your words, the choice, its
  commit and the task it corrects (its pull request and merge commit too, where it has them). It is a new agent: the board
  does not open a finished task's conversation again in another task. The finished task stays as it is; the answer names the
  new one.

The agent undoes the choice with `git revert`, or corrects it, and the work goes its usual way. The open tasks that have the
corrected one in their [`--after`](after.md) are told: one at work by `tell`, in its own herdr session; one not started in its
first prompt (it goes on waiting). Done and archived ones are not. The command says to which of this
machine's it was sent. A task of another machine
(`--after vm-yew:ELA-3`) is told by its own machine, which asks this one every 15 seconds; both machines need a version that does this.

When `tell` refuses the message to an open task, the corrected one or one after it (it waits for a pick, for one), the
correction is added to its description, once, and the command says so (`ajoutée à sa description`). When that cannot be
written for the corrected task, the command fails and the choice stays in the list. A message is sent
once, as any message of the board: one that herdr loses is lost, and your answer stays on the task. The word after the number
is your text, whatever it looks like (`--json` too).

On the board, `To reread` stands beside `Needs you` on the [filter row](board.md#the-filter-row) while there is such a choice. It
shows their tasks, with every choice under its task; every text is whole. In a short window the last line says how many choices are out of view (`↓ 3 choices`), and the wheel goes to them. With another machine shown, its tasks' choices are there as well; you answer them on that machine.

Every day at 8 in Paris, whatever the machine's own zone, the keeper tells [`board.notify`](settings.md) when the list is
not empty: the bell rings, or the command runs once with `HERDR_PROJECTS_EVENT` = `choix à relire`, the number in
`HERDR_PROJECTS_COUNT`, a line in `HERDR_PROJECTS_TITLE` (`2 choix à relire : herdr-projects choix`) and an empty
`HERDR_PROJECTS_ID`. An empty list at 8 tells nothing that day. A keeper that was not running
at 8 counts the list at its first look, once it is back that day: an empty one tells nothing.
