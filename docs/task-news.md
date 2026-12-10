# Task news for a coordinator

**A coordinator never waits for a task: the board tells it.** When a task that names it becomes ready to approve, needs
you, waits for someone else, fails, is merged or done, the coordinator gets one short message in its chat, while its
[autopilot](autopilot.md) is on:

```
Board: PRJ-3 (Fix the login) is ready to approve; PRJ-4 (Export) failed.
```

A task its agent [dropped](waiting-for-you.md#nothing-to-do-dropped) says so, with the reason, while it waits for the
human: `PRJ-5 (Safari login) was dropped: Not reproduced on Safari 19; it waits for the human to end it (finish) or to
write to it`; once ended: `PRJ-5 (Safari login) was dropped: Not reproduced on Safari 19`.

Its rules say the rest: never wait with `sleep`, a polling loop, a watch or a job wait, never look at the board again
and again; when nothing is left to do, end the turn. Its chat shows the message under `Board`, not as your words.

**Autopilot off, nothing is told**, but that a task of a project coordinator's repo waits for approval
([autopilot](autopilot.md), `approval`). You see all of it on the board yourself, and the coordinator would only say it
again. What happens meanwhile is taken note of, never told later: turning autopilot on brings no backlog. A news
message that waited in its queue when it went off is dropped (one already being typed in goes in).

## Whose tasks

- The tasks that name it: those it added. A task you added yourself names no coordinator, and tells none.
- With several herdr sessions on the machine, only the coordinator of the session the task was added in.
- On autopilot, an event one of its wakes says (`autopilot.when`) is said by that wake alone; every other event by the
  board. When no wake can go out (outside its hours, its wakes of the day used, no room, it `needs you`), or its program
  could not be started for it, the board says the event instead. Turned off before that wake went in, nobody says it.
- The message is never a wake: it starts with `Board:`, and its turn is an ordinary one.

## When it is told

- Only when herdr answers: a look that gets no answer (a timeout) keeps the news for the next one, a second later.
- Once per change. A task that waits for your yes, is answered and waits again is news twice.
- As its task stands when it is sent: an event the task has gone on from is said in the past, with where it stands now
  (`PRJ-3 (Fix the login) was ready to approve, now needs the human`). A wake says its events so too.
- What happens between two looks is told too: each change of a task that names a coordinator is kept on it.
- When herdr does not say that it took a message (a timeout), what it said is always told again, at the next event or as
  one of its [reminders](silent.md): twice rather than not at all.
- What a task already was when the coordinator was first looked at is no news, but for one its conversation added since
  it began: nothing floods in after an update.
- A coordinator that is closed or stopped is started by it, in the same conversation. If its program cannot be started,
  the news is kept and it is tried again at the next event, until it was [told again
  twice](silent.md) for nothing. Where none can run (`coordinator.agent none`, its project
  archived), nothing is kept.
- A coordinator in a turn gets it after that turn, and a message of yours in its queue goes first. Until then the news
  waits, and news that comes meanwhile joins it: one news message in its queue at most, every event named. What
  comes while a message is being typed in is told in the next one.

The keeper looks once a second, board open or closed (`coordinator/task_news.rs`).

## Agents do not wait either

A task's agent is told the same in its rules: when nothing is left to do but wait, end the turn; the board wakes it
(your message, a task it waits for done). A Claude Code agent also has a guard that refuses a long `sleep` or a polling
loop before it runs ([how work gets done](how-work-gets-done.md#how-the-board-knows-the-work-is-finished)).
