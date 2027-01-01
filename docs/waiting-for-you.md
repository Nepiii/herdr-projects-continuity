# An agent that waits for you is not finished

**An agent that stops because it needs you (a question, a permission, a sign-in) is waiting, not finished.** Nothing
that follows a finish happens: no check, no review, no push, no pull request, no merge, no "done". The task's row says
what it needs, with its mark (`?`, `!` or the sign-in mark), and stays there until you answer.

This holds for every task, [research-only](research.md) ones too:

- however many times in a row the agent asks (an interview of fifteen questions is fifteen waits and no review);
- whether or not a report or a closing note is already there.

## A chat-only task waits only on a question

A [chat-only task](chat.md) is a conversation. A finished answer puts it [at rest](chat.md#a-finished-answer-rests-a-question-waits-for-you):
it does not need you and nobody is told. It waits for you when its agent reports `blocked`, or when its last line ends
with `?`. Nothing is ever checked, reviewed, pushed or merged for it, and it is done only when you end it (yes on the board,
`herdr-projects finish <id>`).

## How an agent says it waits, or that it is finished

An agent's own report says where its work stands. The board never deduces it from Herdr's status or from the agent's
saved conversation:

| It means | The agent | What follows |
|---|---|---|
| **I am finished** | runs `herdr-projects report <id> --state ready --msg "<one-line summary>"`, then stops | once Herdr shows it at rest, the finish line: check, review, your approval ([how work gets done](how-work-gets-done.md)) |
| **There is nothing to do** | runs `herdr-projects report <id> --state dropped --msg "<the reason, in one line>"`, then stops | the task waits under **needs you** with that reason, its space kept: no check, no review, no push, no merge; you end it with `finish` or start it again ([below](#nothing-to-do-dropped)) |
| **I am waiting for you** | runs `herdr-projects report <id> --state blocked --motif <motif> --question … --suggest … --pourquoi …`, then stops | the task waits for your answer |
| **I am waiting for someone else** | runs the same with `--motif message-tiers --kind other --msg "<who and what it waits for>"`, then stops | the task waits for that person's reply ([below](#waiting-for-someone-else)) |
| **I am waiting for a result I can check** | runs `herdr-projects report <id> --state working --eta <minutes>`, then ends its turn | the board wakes the agent at its ETA |
| nothing | stops with no report | nothing starts: its row says `At rest, no report` ([below](#a-stop-with-no-report)) |

The board cannot read a question or an end out of a last message, a report or a closing note. So every agent's rules
say plainly:

- end your work with `report --state ready`; ask with `report --state blocked`; end work with nothing for a human to
  do with `report --state dropped`;
- a `blocked` holds for **one stop**. Your answer arrives as the agent's next message and ends the wait. An agent that
  asks again runs the command again, every time, also for each question of an interview;
- the last report counts: a `ready` replaces a `blocked` given before it, and a `blocked` replaces a `ready`. An agent
  that goes on working after a report reports again before it stops;
- `blocked` is never run to put off the review of finished work.

The command answers the agent with the same: `Reported: you are waiting, not finished, so no check and no review follow
this stop.`, `Reported: your work is finished. Stop now: …`, or `Reported: your work ends with nothing to do. …`.

`report <id> --state done` (or `error`, or `idle`) run from the task's own agent's pane, or its reviewer's, is refused,
nothing changes and the command fails: the agent reports `ready`, and the board then checks, reviews and merges it.
`ready` is only its own agent's: from anyone else it is refused too. Marking a task done with nothing merged stays yours
(and the Coordinator's, on your word), as does `finish <id>`.

## Nothing to do: dropped

When an agent finds that its work ends with nothing for a human to do (the bug is not reproduced, it is not a defect, the
decision is already tracked elsewhere, nothing was asked), it runs `herdr-projects report <id> --state dropped --msg
"<the reason>"` and stops. That is no ending: the task waits under **needs you**, with that reason as its summary (its
row: `Dropped: <the reason>`), and you are told as for any wait. Nothing is checked, reviewed, pushed or merged, and
nothing is closed: its space, worktree and branch stay.

- **You agree**: `finish <id>`, or the yes key on its row, ends it: done, `Dropped: <the reason>`, cleaned up as after a
  merge. A coordinator may end it the same way; `report <id> --state done` does too.
- **You do not**: a message from you (the board, the web board, `herdr-projects tell`, the Watcher's replies) starts it
  again, in the same conversation.

Dropped is the agent's last word: its own `ready`, `blocked` or second `dropped` after it is refused until you write.
Only the task's own agent can drop it, and only with a reason; once its work is with the board (checking, reviewing,
waiting for your yes), it can no longer be dropped, and neither can one attempt of [several](attempts.md). Every way a
task ends: [when a task ends](task-endings.md).

## A report the agent goes on after

A `ready` is taken only once Herdr shows the agent at rest (or, for a program Herdr cannot read, such as Codex, once
its own turn-end report came after it). An agent may go on after it: a Stop hook that blocks its stop, a notice its
program puts in, a helper's answer. Then nothing is checked or merged meanwhile; at its next rest the last report it
gave decides. A newer report stops a finish line already under way for an older one.

A turn that you or the board start after the report (your reply, words typed in the agent's own terminal, a failed
check or review sent back) cancels it: the agent reports again when it is done with that turn.

## A stop with no report

A stop with no report starts nothing: no check, no review, no merge. The task stays where it is, its row says `At rest,
no report`, and after `board.stuckAfter` (1h unless you set another) it says `At rest, no report · stuck for 3h` and
moves to **needs you**. Before that, it is told twice ([silent sessions](silent.md)). There `Ctrl+L` (or `herdr-projects finish <id>`) finishes it as it is, with what its agent said
last; or reply to the agent. Its saved conversation is still read, but only for what it said last and for an error that
cut it off (a provider error, a lost login): those are told at once, as before.

**A stop on a question is a wait, report or not.** When what its agent said last ends with `?`, the task moves to
**needs you** at once, its row says `asks you` with that line, and herdr shows it as `needs you`: the agent should have
reported `blocked`, but you are not left to find its question hours later. Your reply starts its next turn as for any
wait; `Ctrl+L` still finishes it as it is. It is not told again as a [silent session](silent.md).

## Waiting for someone else

An agent that waits for a client or a colleague reports `--motif message-tiers --kind other`, with who and what
in the message: `herdr-projects report <id> --state blocked --motif message-tiers --kind other --msg "Waits for Alex's answer on the
export format" --question "Relancer Alex ?" --suggest "Attendre son retour." --pourquoi "La demande est partie ce matin."`. It is a wait like the others (no check, no review follow that stop), but it does not need you:

- its row stands under its own group, `waiting on others`, right after `needs you`, in peach, with the mark `…` and
  `waits for someone else` as its State line;
- it is not counted in `Needs you`, rings no bell, runs no `board.notify` command and fires no `needs-you`
  automation;
- the same holds for a [chat-only task](chat.md): a stop reported `--kind other` keeps that kind.

When the reply comes, it is sent to the agent with `herdr-projects tell <id> <text>`, as any answer: the wait ends and
the agent works again. Anything you or a watcher type to it does the same.

Use `--motif message-tiers` alone when the human needs to act on the third-party message.

## The motif of a wait

Give `--motif` with the blocked report. A structured question can be filed without a motif or recommendation and
then waits under Needs you. An unknown motif is refused and the command lists the choices.
`report --title` creates a to-do task. To report a blocked task, name its id or run the report from its own agent.

| Family | Use | Existing names in the family |
|---|---|---|
| `regle-metier` | A rule, decision or approval | `irreversible`, `meta-analyse`, `limite-revue`, `limite-budget`, `choix-code-local`, `test-local` |
| `acces` | A login, token or credential | `acces` |
| `message-tiers` | A third-party message or reply | `client` |
| `outil-en-panne` | A tool failure that needs intervention | |
| `attente-resultat` | A result the agent is waiting for. The command refuses this motif and gives the ETA command below. | |

An agent that asks you and then opens a window of its own blocks what you send: herdr takes no text while it is open
("blocked and requires interactive input"). When the wait is a question (not filed as `acces`) and the window is a
choice or a confirmation of the agent (numbered options, or its program's own permission prompt), your answer, a retry
or `retry <id> <note>` closes it with Esc first, then goes in. A wait filed as `acces` is never made a question,
whatever its words, and neither a login screen of the program itself nor a window of no known shape is ever closed:
they stay a login, for you, as before. A permission it asks for (`irreversible`, `meta-analyse`) is never given by a
retry or `retry <id> <note>`: only by you.

The board alone sets `limite-budget` ([limits](limits.md)) and `limite-revue` ([the gate](gate.md)). The other existing
names still work and keep their original marks. Existing `report.motifs` settings still load.

`choix-code-local` is for a versioned change in the task's worktree. `test-local` is for an isolated test with
no external effects. With a recommendation, a non-empty branch diff and review enabled, the task's own agent may
receive the recommendation immediately. It applies it in the same turn and records the choice and evidence under
“Choix faits sans Jean” in its final report for the reviewer. All other questions take the normal waiting path.

That reviewer gets the text of the report: the files with a report's name, else the first text document of the
folder, else none. A file that is not text (a picture, a PDF, a wrong encoding) never stops the task: the reviewer
gets its name and path and opens it if it needs to. Replacing, adding or removing one asks for a new review at the next
finish. A report that exists but cannot be read (rights, disk) still fails the review, with the reason.

## Waiting for a result

`report --state blocked --motif attente-resultat` replies:

> attends toi-même ; report --state working --eta <minutes> ; le board te réveille à cette heure

Run `herdr-projects report <id> --state working --eta <minutes>` from the task's agent, then end the turn. The
machine's keeper sends “l'heure prévue est passée, relève ton résultat” once the ETA is due, including with the board
closed. A later ETA replaces the earlier one. A reply, a ready report, or leaving work cancels it.

## Reading what it needs, and answering in one key

Agents write the question, recommendation and reasons directly in the report.

```sh
herdr-projects report <id> --state blocked --motif regle-metier \
  --question "Je relève le résultat de « lire » maintenant ?" \
  --suggest "Oui : il a fini depuis 2 jours." \
  --pourquoi "« installer » a réussi, 7 contrôles OK" \
  --pourquoi "« lire » a tourné le 30/11, résultat non relevé"
```

Write the question on one line of up to 80 characters, with visible text before the final `?`.
Write the recommendation as visible text on one line. Repeat `--pourquoi` once per reason, one to three times,
each with visible text on one line of up to 100 characters.
`--msg` can add context. A refusal names the field to correct and leaves the task where it was.

In **Needs you**, each such question occupies one row with the task key, motif and age. Open it with Enter or a click.
**Oui** sends the recommendation, **Non** sends “non”, and **Répondre autre chose…** opens a message to the agent.
The browser keeps your draft visible and warns you if the question changes. The task waits until Herdr accepts
the reply. A refusal leaves the question open and lets you retry.
In the terminal, Tab moves among the buttons and Enter activates the focused button. **Détails** opens the exchanges,
description, worktree, branch and settings. The agent's reply appears below the question while it is open.

Older waits keep their original view. Where a suggestion is available, `Ctrl+Y` sends it.

## After 5 minutes, the coordinator hears of it

**A task that has waited for your answer for `needsYou.escalateAfter` (5 minutes unless you set another; `none`: never)
is told to this machine's coordinator, once per wait**: the top-level Coordinator of the herdr session the task runs in,
on the Mac and on the VM alike, a question of a [chat-only task](chat.md) included (never one at rest), board open or closed (the keeper's tick). One
message, under the board's name:

```
Board: PRJ-3 (Fix the login) has waited for the human for 5m: « Sand or pebbles? ». Its agent recommends: Sand: it
drains better. approve.coordinator is not yes: answer none of them; they stand first in the human's needs you, and
name them first the next time you speak to them.
```

Every wait due at one look goes in one message, a line each (`Board: 4 tasks have waited for the human:` then `- …`):
waits from before this version, or from while the keeper was off, cost the coordinator one turn, not one each.

- **Waits for you** is one test, the one that makes it `needs you` in herdr ([herdr's sidebar](sidebar.md#who-it-waits-for-the-waiting-token),
  `waiting` is `jean`, under needs you): its agent's own `blocked` report, a turn that ended on a question (a
  conversation's too), a plan or attempts to pick, a login. What a coordinator settles (a failed check, a dropped
  task), a merge's yes (its [task news](task-news.md)) or what waits on someone else is never told this way.
- **What the coordinator may do** follows `approve.coordinator`. Under `yes` it answers itself, with `board tell <id>
  "<answer>"`, each one its rules let it answer, and says in one line what it answered; a real decision of yours (something
  that cannot be undone, a message to someone outside, money) it leaves to you. Otherwise it answers nothing.
- **Until you answer, the task stands first in needs you**, before the waits that were not told yet.
- **Once per wait**: a new question (a new report, a new stop) is a new wait, told again after its own 5 minutes; the
  same wait is never told twice. With no coordinator that can run here (`coordinator.agent none`), nothing is told.
- A task of another machine is told by that machine's own board.

## A report saved early

A research-only task's result is a report, and saving it finishes nothing. An agent may save an interim report, add to
it, and keep asking. While the task waits, the report already has its link (the task panel's **Report**), so you can
read what it has so far. The task is finished when its agent reports `ready`.

## Asking cannot dodge a review

A task that waits is never done, pushed or merged. The first `ready` after it is checked and reviewed as usual.

## A review that is already running

If a task turns out to be waiting while its review runs (its agent reported `blocked` after the review began), the
review is **stopped**: the reviewer's tab closes, no verdict is kept, nothing goes back to the agent as a failed round,
and no round is counted. A review of work whose agent still waits for an answer tells you nothing useful. The work is
reviewed when it is finished.

## Details: the two ends of one stop

A stop reaches the board twice, in no fixed order: Herdr sees the agent's pane at rest, and the agent's own turn-end
report arrives. Neither decides anything alone: the task's last report does. With a `blocked`, both only mark the stop
handled; with a `ready`, the first one that finds the agent at rest starts the finish line, once; with none, both only
mark the stop handled.
