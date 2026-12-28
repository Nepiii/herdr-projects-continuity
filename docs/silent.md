# Silent sessions

**A session the board sent something to that takes no turn is told again.** A session is a coordinator or a task's agent.
It is silent when it has taken no turn for `board.silentAfter` (15 minutes unless you set another; `none`: never):

- **a task's agent**: its task is at work, and it has been at rest with no report, or its program is gone, or it
  never started on what was typed in (`Not started`), that long;
- **a coordinator**: what was typed into it that it took no turn on, or that could not go in: [task news](task-news.md),
  an event an [autopilot](autopilot.md) wake said, your words, an agent's. Each has its own time: a newer message does
  not put off an older one's. With its autopilot off, task news waiting to be told again is let go: no news goes to it
  then, reminders included; your words and an agent's are still told again.

The board sends it `Board: no turn from you for 15m` with what waits, in the same conversation, and starts its program
if it is not there. **Twice at most for the same wait.** Then the task needs you, with the reason `Session silencieuse: no
turn after 2 reminders`; the finish key and your reply take it on from there, as for one that is
[stuck](waiting-for-you.md#a-stop-with-no-report). For a coordinator, it is each
task the message was about: the one the news named (if what it said is still so), the one whose agent sent it, or the one
you had open. It stands under **needs you** with that line, also when it is ready or done: its stage is left as it is (`approve`
and the yes key merge it as before), and the mark goes when the coordinator takes a turn, or the news no longer holds.
Words about no task mark nothing. News it never
received starts nothing more, and is told once its program runs.

News that could not go in is tried again when its time comes: that is one of its two. A new event that starts the program
anyway carries it too, which uses up none. A start for one event never carries another's news that had its two, nor news
of a task that waits for you: that is told once the program runs. So is news that had its two. Where herdr
never said that it was taken, a program that runs is given it again after 15 minutes, later each time, until herdr does.

A reminder is put into words as it goes in: a task that came to wait for you since is left out, and one that has gone on
is said in the past ([task news](task-news.md)). What was typed in without a word of herdr that it was taken goes in again in the same way, with the
next event or as a reminder; in that case also to a coordinator you stopped, and with `board.silentAfter none` after 15
minutes.

A report of the agent, words sent to it by anyone, or a turn typed in its terminal begin a new wait.

## Never told again

- a coordinator, about a task that waits for you or someone else, is queued, after another, or at a usage limit;
- a session in a turn, or with a helper of its own still at work;
- a task that waits for you or someone else, or is with the board (check, review, approval, merge);
- a [chat-only task](chat.md), and a chat with reviewed work: the next word there is yours;
- a task that is queued, after another, stopped, done or archived;
- one a provider's usage limit stopped, or whose provider is at a limit that has not reset;
- a coordinator you stopped (but for what was typed in and never taken: news starts it), and an autopilot wake of turning on or of its timer (no event waits in it);
- a session of another herdr session: the keeper's pass of that one tells it.

It works on autopilot or not, board open or closed (`silent.rs`).
