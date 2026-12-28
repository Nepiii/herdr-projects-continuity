# Herdr's sidebar

**Herdr's sidebar shows a small copy of each live agent's row on the board**, in the same words: the task's number and
title, who is on it and where it stands, and the percent and time to go. Not what the agent says it does (`Reading the
list code`): that stays on the board. But what runs on the task without its agent (the board's check, a review, the QA,
GitHub's checks, a merge) is said with its detail, and so is why a task waits for you or what went wrong. And the task's
pane carries the `activity` token, for a sidebar plugin that draws an animation for it
([what runs without the agent](#what-runs-without-the-agent-the-activity-tokens)), and the `waiting` token, who the task
waits for ([who it waits for](#who-it-waits-for-the-waiting-token)).

There is one entry per live agent: a task's agent, its reviewer while a review runs, and the Coordinator. A task nobody
is on (to do, done and cleaned up) has no pane in Herdr, so no entry.

**A done task leaves the sidebar by itself**: once it is merged (here or on GitHub), finished with nothing to merge, or
called done by you, its whole space closes. That is the setting `workspace.cleanup`, on unless you turned it off. A
space that stays has a reason, and the task's line says it (`Kept: … (uncommitted changes)`): see
[when a task is done](how-work-gets-done.md#when-a-task-is-done) and
[a done task stays in the sidebar](troubleshooting.md#a-done-task-stays-in-herdrs-sidebar).

To get all three rows, let the board add its sidebar rows to Herdr's config on its first screen ([installing](install.md)).

## The three rows of an entry

```
 ◐ HSW-152 Show automations in the m…      1. Herdr's dot, the task's number and title
   agent · working · R#1 PR#113 · 6m       2. who is on it, where it stands, its detail, review round, pull request, tags, time
   8% 16m                                  3. the percent and the time to go
```

### Row 1: Herdr's dot, the number and the title

As on the board: `HSW-152 …`, the repo's key and its number ([task numbers](task-numbers.md)). The number comes first
and Herdr cuts a row at its end, so a narrow sidebar cuts the title, never the number. The machine's name stands before
it only where the sidebar shows more than one machine: that is Herdr's own `machine` token.

### Row 2: who is on it and where it stands

From the one list of status words (`crates/core/src/status_words.rs`):

| The row on the board | Row 2 of the entry |
|---|---|
| `◐` the agent works | `agent · working` |
| `◑` under review | `reviewer · under review` on the reviewer's entry, `agent · under review` on the agent's, with the round (`R#2`) |
| `◑` the fidelity QA ([QA](qa.md)) | `reviewer · QA`, `agent · QA` |
| `◇` the board starts it, sets up, pushes or merges | `board · starting`, `board · setting up`, `board · pushing`, `board · merging` |
| `◇` the board runs the check | `board · checking · 31/47 tests · 2m/5m`: its count, the time so far and a full run's usual time (`board · checking · 2m` with no count and no earlier run; `· waiting for its turn · 2 ahead`; `· already passed for this code`) |
| `◇` the merge waits for GitHub's checks | `board · waiting for GitHub CI · build, test`: the checks still running, by name (`not started` before the first) |
| `◇` the merge waits for its turn | `board · waiting to merge · herdr-projects/84 goes first` (the task's id) |
| `◷` waits for a free slot, `Q#2` | `queued`, and row 3 says `Q#2`: its place in the queue, where a working task has its percent |
| `◷` queued after other tasks ([one task after another](after.md)) | `queued after SKL-6` |
| `?` asks you | `asks you` |
| `!` asks for your OK | `asks for your OK` |
| the sign-in mark | `needs a login` |
| `◆` passed, waits for your yes | `ready to approve` |
| `!` its review failed | `review failed` |
| `×` went wrong (a failure, a merge or a pull request that failed) | `went wrong` |
| finished, but its branch cannot be brought up to date | `behind main` |
| waits for you, with no kind (a reviewer's dialog, stopped without a summary) | `needs you` |
| stopped, put back | `to do` |
| done, while its space is still open | `done` |

- Somebody is named only while somebody is on it. A waiting task says what it waits for.
- A task that waits for you says why, in one line, after the words: `asks you · Sand or pebbles?`,
  `asks for your OK · Need your OK to delete the test data`, `needs you · Stopped without a summary`. One that went wrong
  says what: `went wrong · The check failed: 2 tests`; a failed review its findings, `review failed · 1 critical`.
- The detail comes right after where it stands, so a narrow sidebar cuts the tags and the time first.
- Then the review round and pull request as the row writes them (`R#1 PR#113`), the task's tags (`[chat]`,
  `[research]`, `[auto]`), and last the row's time: `6m` for how long it has worked, `2m ago` for how long it has waited.
- The time is by the minute (`<1m` before the first): Herdr shows what it was last told, and the board does not write
  every second. It stands last, so a narrow sidebar cuts it first.

### Row 3: the numbers, bare

The percent (or the place in the queue) and the time to go, where the row shows them: `8% 16m`, `20h` from a thousand
minutes on. Never the word `left`: the sidebar is narrow, and a number after a percent can only be the time to go. Empty
when the row has no numbers.

### The reviewer, the Coordinator and the spaces

- **The reviewer's entry** names the task the same way, with `reviewer` as who. During a review the task has two
  entries, each for its own pane: `reviewer · under review` is the reviewer's, `agent · under review` the agent's whose
  work is reviewed. The rest of their words are the same, and each has its own dot.
- **The Coordinator** is named `Coordinator` and shows what the line above the board's box says: `Coordinator · idle`,
  `Coordinator · working`, `Coordinator · asks you`, with what waits to go in (`· 1 message waits to be sent`) and its
  latest message under it. Herdr's own words for it would be `sw-coordinator` and `done`.
- **The spaces part** follows the same rule: a task's space is named with the task's number and title
  (`HSW-152 Show automations…`), with the row's percent and time to go under it. A task waiting for you to pick one of
  its attempts has none: its attempts' entries say `pick one`.
- **Only the task's own pane and space.** herdr hands the id of a closed pane or a removed space out again (after it
  restarts, or once you removed a done task's space yourself), but never a terminal's. A pane under the task's id in a
  terminal the task was never seen in is not the task's, even in its own folder: the board names nothing there and
  takes nothing off, and the task's row says its agent is gone. Its space is named only while its pane is in it, and a
  coordinator's pane or space is never a task's, whatever the task's old link says. After herdr restarts, the pane is
  the task's again once herdr shows the task's agent running in its new terminal.

## What runs without the agent: the `activity` tokens

**While something runs on a task without its agent, the task's pane says so in two tokens**, so that a sidebar plugin
can show it as under way, as Herdr shows a working agent. herdr-radar draws its animation from them (task RDR-1). The
board writes no state to Herdr itself ([what is Herdr's own](#what-is-herdrs-own)).

| Token | Value |
|---|---|
| `activity` | what runs, one word (below); absent when nothing runs or the task waits for you |
| `activity_since` | when it began, in milliseconds since 1970 (UTC); absent with `activity` |

| `activity` | When | `activity_since` is |
|---|---|---|
| `check` | the board runs the repo's check, or waits for its turn to | when the check began |
| `tests` | the same, once its count names tests: a check turns from `check` to `tests` at its first count | when the check began |
| `review` | the reviewer is at work on the task | when the review round began |
| `qa` | the fidelity QA's agent is at work on it | when it began |
| `ci` | the merge waits for GitHub's checks on the pull request | when the board first found them running |
| `merge` | the board pushes, merges, or waits for its turn to merge | when it waits in line, else since the row's time |
| `setup` | the board sets up the worktree (`workspace.setup`, a script) or starts the agent | the row's time |

A task queued for a free slot or after other tasks, or whose agent's turn waits to be tried again after a provider error,
has none: nothing runs on it yet.

The contract, for whoever draws it:

- **Only on the task's agent pane**, from the source `plugin:herdr-projects`. Never on the reviewer's or the QA's own
  pane: an agent works there, and Herdr shows that itself.
- **Absent, never empty**, when nothing runs: the board clears both tokens. A task that waits for you (it asks, asks
  for your OK, needs a login, is ready to approve, went wrong) has none: it is not under way.
- **Written when it changes**: with the rest of the entry, within the second of a change of step
  ([how it gets there](#how-it-gets-there)). `activity_since` does not move while the step lasts.
- **A value not in this list** may come in a later version: show it as under way, with a symbol of its own or none.
- After a Herdr restart the board writes them again, as it does the shown name.

What Herdr says of a task's pane at each step (`herdr pane get`, on Herdr 0.9.5):

```
agent at work        display_agent "agent · working · 3m"                                 progress "40% 6m"
check, with tests    display_agent "board · checking · 31/47 tests · 3m/5m · 3m"          activity "tests"  activity_since "1795872904285"
check, its turn      display_agent "board · checking · waiting for its turn · 2 ahead · 3m" activity "check"
review               display_agent "agent · under review · R#2 PR#77 · 3m"                activity "review"
QA                   display_agent "agent · QA · R#1 · 3m"                                activity "qa"
GitHub's checks      display_agent "board · waiting for GitHub CI · check, macos · PR#77 · 3m" activity "ci"
merge, its turn      display_agent "board · waiting to merge · herdr-projects/84 goes first · 3m" activity "merge"
asks you             display_agent "asks you · Sand or pebbles? · 3m ago"                 waiting "jean"  state_labels idle/done/unknown/blocked "needs you"
went wrong           display_agent "went wrong · The check failed: 2 tests · 3m ago"       waiting "coordinator"
```

Each of the steps that has `activity` also has `waiting "board"`; the agent at work has neither.

A task of another machine has them in that machine's Herdr: `herdr --machine VM pane get <pane>` reads them from here.

## Who it waits for: the `waiting` token

**A task's pane says who the task waits for, in the token `waiting`**, so that a sidebar plugin shows a question for
you only where there is one. A failed review the coordinator may settle waits for no answer of yours; a
conversation at rest waits for nobody. Written with `activity`, by the same
rules (only on the task's agent pane, absent rather than empty, written when it changes, again after a Herdr restart).

| `waiting` | When |
|---|---|
| `jean` | a real question or decision of yours: its agent's own `report --state blocked` (a question, a permission such as a database migration, a login), a plan or attempts to pick, a login the board needs, the reviewer asking you, the token limit (`limite-budget`), the agent's own dialog (a permission prompt), a turn that ended on a question with no report (a conversation's too); and, without `approve.coordinator yes`, a merge's yes (a risky one too) and a stop at the review limit |
| `coordinator` | what a coordinator may settle: under `approve.coordinator yes`, a merge's yes (a risky one too, a failed review, a merge that failed or is behind main) and a stop at the review limit (`limite-revue`); whatever that setting says, a failure to send back (the check, setup, no summary, a conflict with main its agent could not resolve, another limit) and a dropped task to end |
| `board` | something runs on it without its agent: the value of `activity` says what |
| absent | nobody: its agent is at work, it waits on others or for its provider's limit to reset, it is to do, done or archived, a conversation at rest, or it is a stop no one asked for (an agent at rest with no report, a silent session, no progress) |

- **An agent's report counts while it is the wait the task is in**: once you answered and a later turn ended with other
  words, it no longer does.
- **A conversation** (chat only) that ended on information (`… Tu peux fermer cette session.`) is `at rest` and waits for
  nobody; it stays open until you end it. One that declared a wait, or ended on a question, waits for you ([chat-only
  tasks](chat.md)).
- **A turn that ended on a question** with no report (its agent's last line ends with `?`) waits for you too: its row
  says `asks you` with that line, and no longer `At rest, no report`.
- **A value not in this list** may come in a later version: show it as waiting, with no question mark.

## When a sidebar plugin draws its own rows

herdr-radar, among others, replaces Herdr's sidebar rows with its own (`[ui.sidebar.agents]` in Herdr's config). Its
rows show its own tokens: the space's name, then the agent's terminal title (for a task, a slug of its branch such as
`ch14-06-mise-en-service-du-19`), and none of the values the board writes (`agent`, `$progress`). The board's words are
still on each pane, but such rows do not show them: the plugin itself has to read them (`display_agent` and the
`activity` and `waiting` tokens above). The board does not rewrite another plugin's rows.

## With and without the plugin's sidebar rows

Herdr's default sidebar shows a space's name, the tab's name and the agent's shown name, and no custom value. So:

| | With the rows ([installing](install.md)) | Herdr's default rows |
|---|---|---|
| Row 1 | `HSW-152 Show automations…` | `HSW-152 Show automations… · Agent`: the tab's name too |
| Row 2 | `agent · working · R#1 PR#113` | the same |
| Row 3 | `8% 16m` | not shown: Herdr's default rows show no custom value |
| A space | its name, its branch, the percent and time to go | its name and its branch |

The plugin's rows hide the names of a task's own tabs (`Agent`, `Reviewer #1`): they say nothing the next row does not.
A tab of your own named exactly `Agent` is hidden on row 1 too. An agent that is not the board's keeps Herdr's own
entry: its space, its tab, its name.

## What is Herdr's own

- **The dot is Herdr's**, in Herdr's colours: its own reading of the pane (working, idle, done, blocked). The board writes
  no state to Herdr. Telling Herdr a task is blocked would make Herdr stop watching the pane
  ([checked on Herdr](checked-on-herdr.md)). So a task that asks you has Herdr's done or idle dot, and the words beside
  it say exactly where it stands.
- **Its status word says `needs you`** while the task waits for you under **needs you** (`waiting` is `jean`): the
  board relabels Herdr's `idle`, `done`, `unknown` and `blocked` on the task's pane (`--state-label idle=needs you`,
  display only: Herdr goes on reading the pane, and the dot stays Herdr's), never at rest for a task that waits for
  you. Cleared the moment it no longer waits for you; `working` is never relabelled, and neither is a merge's yes
  (`ready to approve`, which has its own words). A sidebar plugin such as herdr-radar draws it red, with its question
  mark, from `waiting`. A pane whose agent's program has ended has no agent row in herdr-radar: there the task's row
  on the board, and the coordinator after 5 minutes ([waiting for you](waiting-for-you.md#after-5-minutes-the-coordinator-hears-of-it)), say it.
- **The cutting is Herdr's.** Herdr shares a row's width between its values and ends a cut one with `…`. At its default
  width of 26 cells a long row is cut; `sidebar_width = 36` under `[ui]` in Herdr's config shows more. Herdr keeps at
  most 80 characters of any value: the board cuts a longer line itself, with `…`.

## What Herdr 0.9.3 cannot do here

- **The Coordinator's first row reads `~ · Coordinator`**, not `Coordinator` alone. It lives in a tab of the home space,
  and a sidebar row can hide a value only by the value itself: hiding `~` would hide it for every agent of yours in the
  home space.
- **No marks of the board's own.** The row's `?`, `!`, `◑`, `◇`, `◷` and `◆` cannot be drawn: an entry's icon is Herdr's
  state icon, which only Herdr's own five states have. The words carry it.
- **No colour by status.** Herdr can colour a value by rules on its text, set in your config. The plugin's rows only dim
  the Coordinator's message, as the board greys it.
- **No bar.** The percent and time to go are there; the row's bar is not.
- **Not in the collapsed sidebar or a phone-width window.** Those keep Herdr's own compact layouts, which sidebar rows do
  not change (Herdr's configuration page says so; not tried here).
- **Another machine's tasks** are written by the plugin on that machine, into that machine's Herdr. They show here when
  this Herdr is connected to it and that machine runs this version of the plugin.

## How it gets there

- **One writer, no words of its own.** The board has one writer for all of it (`crates/flow/src/flow/sidebar.rs`). It
  draws the task's row with the board's own code, without colours (`crates/flow/src/flow/sidebar_entry.rs`).
- **When.** Whoever ticks (the keeper or an open board) writes an entry once a second when a word of it changed: as
  often as the board redraws its own rows. When a task comes to wait for you, goes wrong, is taken up again or ends,
  whatever did that writes the entry at once, without waiting for the tick.
- **No fights.** The Watcher and the check only keep what they find on the task ([the Watcher](watcher.md),
  [the check's progress](check-progress.md)). They write nothing to Herdr themselves, so no two writers fight over a
  line.
- **After a Herdr restart.** Herdr keeps none of this when its server restarts. The board notices on its next tick, by
  Herdr's own reading of the pane (the shown name it wrote is gone), and writes every entry of that Herdr again.
- **Nothing stale is left.** What was written is replaced, never left to expire. A task that is stopped, done or moved
  on gets its new words at once, or within the second. An entry goes with its pane (Herdr drops what was written about a
  closed pane). A task archived or removed while its pane lives on has the board's words taken off it.
- **As what.** It is written as Herdr's display metadata (`herdr pane report-metadata`, `herdr workspace report-metadata` and the space's name), from the source `plugin:herdr-projects`. Row 2 is the agent's shown name, row
  3 the token `progress`, what runs without the agent the tokens `activity` and `activity_since`, who it waits for the token `waiting`. The token `summary` is only the Coordinator's: on a task's pane and space it is cleared, so a
  line an older version wrote goes away by itself.
