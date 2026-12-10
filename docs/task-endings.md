# When a task ends, and what closes its space

**A task is closed and cleaned up only when it is truly finished: its work merged, or ended by you or a coordinator.**
An agent that says there is nothing to do, a question nobody answered, a wait or a failure never ends a task and never
cleans up its space: the task waits under **needs you**, with the reason on its row.

This page lists every way a task becomes `done`, and everything that closes a task's herdr space, as the code does it.

## Done

A task is `done` when its stage is `done`. Nothing else makes it done. It then stays done: only a message to it or a
new delegation starts it again ([when a task is done](how-work-gets-done.md#when-a-task-is-done)).

A task reaches `done` in these ways, and no other:

| How | Who decides | What it says |
|---|---|---|
| **Merged by the board**: after your yes, or by itself under `merge.by itself` | you (or a coordinator under `autopilot.approve` / `approve.coordinator yes`), or the setting | `Merged …` |
| **Merged on GitHub**: its pull request merged there | whoever merged it on GitHub | `Merged: <pr>` |
| **Nothing to land**: its agent reported `ready`, and the finish line found a branch that brings main nothing | the finish line | the agent's summary, with why there was nothing to land |
| **Already on main**: the same, the agent having merged its own pull request or pushed to main itself | the finish line | the agent's summary, with why (already on main); the issues of `merge.closes` are closed as after a merge |
| **A research report**: a research-only task's report, read by the reviewer unless `review.when never` | the finish line | the agent's summary, the report's link |
| **Carried on after a limit**, when it had been reviewed with nothing to land | you or a coordinator (`retry`), or a higher limit you set, which the board sees at its next look | the review's words |
| **Chat ended**: a chat-only task, when you end it | you or a coordinator (`finish`, the yes key) | `Chat ended` |
| **Marked done**: `report <id> --state done` | you or a coordinator | your words |
| **A dropped task ended**: `finish <id>` or the yes key on a task its agent dropped | you or a coordinator | `Dropped: <the agent's reason>` |

`finish <id>` on a task with no summary (`At rest, no report`), stuck, or stopped at a limit is no ending of its own: it
takes the work as it is through the check, the review and your yes, and the task ends by one of the rows above. So
does a chat with a reviewed task that changed its code: once you are done (`review.afterChat` quiet), the finish line
runs again on it by itself.

**`finish` and `report --state done` are yours, or a coordinator's.** A task's agent marking its own task done is
refused, and so is any other agent's session: `<id> was not finished: only the human, or a coordinator, ends a task`.
Nothing changes. ([Who speaks](who-speaks.md) says how the board tells you, a coordinator and a session apart.)

## Never an ending

- **An agent's `dropped`.** The agent's `report --state dropped --msg "<why>"` is no ending: the task waits under
  **needs you** with `Dropped: <why>`, its space, worktree and branch kept, and you are told as for any wait
  ([nothing to do: dropped](waiting-for-you.md#nothing-to-do-dropped)). You end it with `finish <id>` or the yes key, or
  write to it to start it again.
- **No answer, however long.** A task that waits for you waits: no time closes it. `board.stuckAfter`,
  `board.noProgressAfter`, `board.silentAfter` and `autopilot.needsYouAfter` only move a task to **needs you**.
- **A wait of any kind**: a question, a permission, a login, your yes to merge or to a plan, a pick among attempts, the
  review limit, a token or time limit.
- **A failure**: a failed check, review or merge, a pull request closed on GitHub without merging. The task waits as
  failed, its work on its branch.

## What closes a task's space

A task's herdr space (its tab in herdr's sidebar, where its agent runs) closes in four ways.

1. **The clean-up after done** (`workspace.cleanup`, on unless you turn it off). It runs only on a task whose stage is
   `done`: its space closes, its worktree and branch go, unsaved or unmerged work kept. A space in use is tried again
   about every half minute ([when a task is done](how-work-gets-done.md#when-a-task-is-done)). With
   `workspace.cleanup false` a done task keeps all of it.
2. **Archive** (`archive <id>`, the archive key, `archive --done`, archiving a whole project). Its space closes, its
   worktree, branch and history stay. A task whose agent or the board is at work on it, or that merges, is refused. **A task that waits** (it asks you, wants
   your yes to a merge or a plan, waits for a pick, failed, is stopped, or has no summary) **is archived only by you, or
   by a coordinator under `approve.coordinator yes`**; anyone else is refused (`<id> was not archived: it waits …`)
   and the task is left as it was. A done task, or one to do, archives for anyone. `archive --done` archives done tasks
   only. Archiving a whole project whose tasks work or wait follows the same rule, checked before anything is stopped
   (also when another machine asks: who speaks goes with the request).
3. **Clear** (`clear <id>`): the space, the worktree (without force), the branch only if merged, and the task itself.
   The same rule as archive for a task that waits.
4. **Sleep** (`agents.sleepAfter`, 60 minutes): the one closing that comes with time. The agent of a task that waits,
   at rest that long with nothing else running in its space, has its space closed to free its memory. It is no
   ending: the task stays where it was, under **needs you** if it waited for you, and its worktree, branch and
   conversation stay. Your reply opens it again in the same conversation ([sleeping agents](sleep.md)).
   `agents.sleepAfter none` turns it off.

Nothing else closes a task's space. Inside it, tabs of the board's own close when their part is over: the reviewer's
after its review, a plan's, the attempts not kept. A task delegated again starts in a new space, and its old one closes
once it is free. Temporary files are freed for done and archived tasks only ([disk space](disk-space.md)).
