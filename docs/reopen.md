# Reopening a finished task in its conversation

**`herdr-projects reopen <id>` gives a task that is done, dropped or archived its window back, with its agent in its
own last conversation.** Nothing is for you to run: an agent or the Coordinator runs it when you ask to reopen a task.

```
herdr-projects reopen PRJ-67
herdr-projects reopen PRJ-67 --session 68689035-…   # an older conversation of that task, by its id
```

## What it does

- **The same conversation.** Its agent's program is started again on the conversation the task last had
  (`claude --resume <id>`, and each program's own way of resuming), so the history is on screen and the id stays the
  same. The board starts no new conversation for it, ever: if that conversation's file is not on this machine,
  `reopen` is refused and nothing changes (`Conversation … of … is not on this machine`).
- **The same folder.** It starts in the folder that conversation ran in, as the conversation's own file names it. A
  worktree the clean-up removed after the merge is made again at the same path, on the task's branch: the branch itself
  when it is still there, otherwise made again on the last commit of its work (its pull request's head). Its
  `workspace.include` files are copied in and its `workspace.setup` runs there, as at a first start, before its agent
  starts: a launcher in front of the program (a team's own, on a VM) refuses a checkout that lacks what
  the setup installs. A setup that fails opens nothing: `reopen` says what it printed and removes the worktree again.
  When the program quits as it starts without saying "error", `reopen` quotes the last lines it printed.
- **Archived** too: it comes out of the archive while it is reopened. A task archived before it was through (waiting
  for your yes, stopped) is reopened the same way, as a chat; `finish` then puts it back where it stood (its stage,
  its line, its review), in the archive with its space closed: nothing of it ends, its work stays in its worktree. Its
  review stays valid after a chat that changed nothing; it is marked out of date only if the chat changed the code.
- **A chat.** The task is then a [chat-only](chat.md) conversation: its agent is told the chat's rules (change nothing,
  commit nothing), and nothing is checked, reviewed, pushed or merged. It is at rest until you write, and after each
  finished answer, as any chat: nobody is told, and only a question waits for you. Its row says
  `Reopened in its conversation: your turn` until its first stop.
- **`finish <id>` ends it** (or yes on the board, as for any chat): the task is done again as it stood before, with
  its own line and summary, chat only or not, archived again if it was (one archived before it was through is not
  done: it is back where it stood). Its worktree is cleaned up again by the usual
  rules: one with changes is kept, and the line says where.

`--session <id>` names another conversation of the task, never another task's: it is taken only when the board started
it for this task: its very first message is the board's first prompt, `Work board task <id>, role: agent. …`, naming
the task. A later message quoting that line, the program's own words or a tool's output prove nothing. A conversation
started for another task, one that does not start with the board's prompt (a Claude Code started by hand, wherever it
ran), or one run in a worktree the board did not make for this task (another task's, or one made by hand: only the
task's own or one on its branch) is refused, and nothing is opened. So `finish`, whose clean-up removes the task's
worktree, never removes one that was not the task's. It is one it had before it was delegated again, which
started a new conversation and so a new id on the task. It is taken only for a task that is done, dropped or archived.

Two reopenings of one task at once are taken one after the other: the second finds it reopened and only opens its
window, with or without the same `--session`. Asked with another conversation while it is reopened, it is refused
(`finish` the chat first). A reopened task archived again, or a [chat-only](chat.md) task archived in the middle of its
conversation, is a chat already: it only comes out of the archive and its window opens, and `finish` ends it as usual.

A task still under way and not archived (working, waiting, stopped) is only opened, as going into it on the board is:
its space opened again and an exited agent started again in its conversation. It takes no `--session`.

## Why delegating a finished task again starts afresh

`delegate` (and a message to a task that was merged and cleaned up) starts a **new round** of work: a new worktree, a
new branch and a new conversation; what the last round left is forgotten, its conversation id among it. That is what
a new round is for. To go on talking with the agent that did the work, reopen it instead.
