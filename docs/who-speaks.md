# Who speaks

Only you start a task's counts again (`review.rounds`, `review.total` and the other rounds) or give a limit of tokens
once more. An agent's session never does: its message or its command starts the turn, and the counts and the limit stay.
On a task stopped at its tokens it is refused, and so is its change of a `limit.*` ([limits](limits.md)). Under
`approve.coordinator yes` a task stopped at the review limit is the exception: [a coordinator](#a-coordinator-says-your-yes),
and once [a session you talk to](#a-session-you-talk-to-starts-a-task-again), start it again in your place.

It is you when:

- you press a key of the board (in a terminal, in herdr or in the web UI; on another machine's task too);
- you run `herdr-projects` in a terminal that is no agent's.

It is a session in every other case: a coordinator (also when it passes your words on), autopilot, a task's agent or
reviewer, Claude Code or Codex in a pane or outside one, a service, a text typed in the
pane of a task (nothing tells yours from one an agent types there through herdr; but see [your answer typed in the
session](#your-answer-typed-in-the-session)), and whatever cannot be told.
A message you send from the board or your own terminal starts a stopped task's counts again ([the gate](gate.md)
says what does for `review.total`). The task's chat names its words the same way.

Claude Code sets `CLAUDECODE` and `AI_AGENT` for the commands it runs, Codex `CODEX_THREAD_ID`, and neither gives them a
terminal (seen 2026-11-24 on macOS: Claude Code 2.1.331 and Codex 0.171.0). A command that another
machine asks for says who speaks there; one from a version that does not say it counts as a session's.

## Your answer typed in the session

A task that waits for you (a question, a plan, a yes to give, a choice) can be answered in its own session too: what
you type in its agent's box is recorded as your answer, as one given on the board is. Its `answered` line in the
measures says `jean`, its words go into the task's `said-by.jsonl` as yours (`by: you`), the question shows answered,
and its chat names them yours. The answer is for the question shown when you typed it: nothing to copy from it.

How the board knows: a Claude Code agent starts with a hook of the board's (`prompt-typed`, on UserPromptSubmit) that
notes each prompt that goes into its box, with its time (the task's `prompts.jsonl`). When the wait ends, the newest
prompt noted since the question was asked is yours, unless:

- the board typed those words itself (for you, a coordinator, a session's `tell` or on its own: it notes each text it
  types), or was typing an answer from the board at that moment;
- another session sent it: it starts with the frame of a message from another session (`┌─ MESSAGE D UNE AUTRE
  SESSION`, as a team's own tool frames it) or with Claude Code's own (`Another Claude session sent a message`).

A tool's output is never a prompt, so words in it never count, whatever they say. Then nothing else changes: the turn
goes on as one typed in the pane always did, and the counts and a limit stay (only the board's keys and your own
terminal start them again).

Its limits:

- Only Claude Code has the hook, and only an agent started since this version (a reviewer has none). Codex, pi and
  the others keep the old rule: a text typed in their pane is a session's.
- A session that types bare words into a task's pane through herdr (`herdr agent prompt`, `pane send-text`), without
  the frame of a message from another session, cannot be told from you: herdr does not say who typed. The sessions of
  this machine send through the board (`tell`) or with that frame. The same goes for the task's own agent if it ran
  the board's hook command itself, with the key its launch gave the hook: nothing stops it but its rules.
- herdr may see the new turn before the hook has noted its prompt: the board then waits for it up to 1.5 seconds.

## A coordinator says your yes

`approve` of a risky task and `approve --anyway` are yours ([risk](risk.md), [QA](qa.md)). Under
`approve.coordinator yes` (a board setting, `no` as it comes) a coordinator's are taken as yours: it may `approve` and
`approve --anyway` any task that waits for a merge, a risky one too, also in an autopilot turn, where none of autopilot's
own rules on `approve` then apply to that merge. A plan or an agent's permission prompt is not that yes: autopilot's
rules still hold for them. One that the board's own failed check stopped takes `approve --anyway --why`, with GitHub's checks
green ([a yes over the board's failed check](approve-over-check.md)). The same goes for a task stopped at the review limit (`limite-revue`, [the gate](gate.md)):
under `yes` a coordinator's `retry`, `tell`, `review` and `fix` of it start it again as yours do, its counts at 0 (in an
autopilot turn, `retry` and `tell`); under `no` they are refused, as a session's are. An ordinary session may do it once
([below](#a-session-you-talk-to-starts-a-task-again)). It is a coordinator when its pane is a coordinator's (or, from another machine, the command says so), and
no task's pane is the one it runs in. A task's agent or reviewer stays refused.

Only you change `approve.coordinator`: `set` or `unset` from a coordinator or a session is refused and changes nothing.

Under `yes` a coordinator does these actions itself instead of asking you for them: its rules say so, and never ask you
for a key of the board, a board command to type or an "approve it" (`retry`, `review`, `fix`, `approve`,
`approve --anyway`, `finish`, `tell`). A message of a coordinator that asks you for such an action never reaches you,
whatever its program and even one started before this rule: the board leaves it out of everything it shows of the
coordinator (its last message, its chat, its row, `coordinator status`) and says in its place that it held one back.
When such a message ended the coordinator's turn, the board types the order to do it itself into its chat, as a message
that starts with "Board: Held back by the board", once per turn and at most three turns in a row. A Claude Code
coordinator also starts with a Stop hook (`coordinator-guard`) that sends the message back before its turn even ends,
every time it asks. The board's order does not repeat the words it held back, and a stopped coordinator is never
started again for it. A message that asks you for a real decision (something that cannot be undone or costs a
lot, a business question, an open question such as "which retention do you want?") passes, and so does one that only
says what was done. The whole message is read: the task or the command may stand in another sentence or block than
the request. A question where the coordinator announces its own next step ("… before I run board tell DEMO-129") passes.
A verb of the board counts only when it aims at a task or the board (its id, PR, review, check, agent, a merge): said
of a product's behaviour ("une seule alerte, sans relance", "une alerte qui relance le client") it asks nothing; asked of
you ("Tu relances le dossier ?", "Approuve les messages ?") it still counts, the task may be named before. A question
about a business rule, a commitment, money, production or someone outside always passes.
Many of these verbs are also a present or a noun, and are said of a script or a person too
(`crates/flow/src/coordinator/aim.rs`). One counts only when it is said to you: not of someone else ("Alice lit le mail et
renvoie Bob vers Chloé", "le board réessaie"), named ("une relance échouerait") or quoted (« approuve-la »). And it must
aim at the board: by its own sentence, or by the one it refers to when it acts on another thing or a pronoun ("J'ai relu
ce script. Tu peux le relancer sans risque" passes). A verb with no object of its own ("si l'envoi est refusé, réessaie")
takes it from its sentence or the one right before (`crates/flow/src/coordinator/object.rs`): a task, its review, a merge
count; a page, a form, a file do not. After "il a résolu le conflit et relance …" the verb is still the agent's. A short
order alone ("Relance-la.", "Approuve.") counts as soon as the message speaks of a task, unless the sentence right before
is about such a page or file.

Two asks always pass, whatever their words:

- an ask for what the board refuses a coordinator on a task, as the task's state says
  (`crates/flow/src/coordinator/jeans_own.rs`): the yes to a risky task whose risk review does not let a coordinator
  give it, to a plan or a pick that waits for you; carrying on with, or taking as it is, a task stopped at its tokens;
  a retry of a task whose autopilot retries are used. Each sentence is judged on its own, by its tasks and its action
  (its words, or the key it names): an ask about an ordinary task, or for an action the coordinator may do on that task
  (sending the work back), is still held back;
- the answer to your own question in the same turn on how to do an action of the board on a task ("donne-moi la
  commande pour approuver DEMO-118", "how do I approve it?"), or to your paste of a try of it that failed
  ("herdr-projects: command not found"), when every ask of it is for that action (and those tasks, if you named any).
  The guard's own word back to the coordinator, by its hook or typed by the board, does not end that turn. A question about anything else ("how do I read the review?", "comment je relance le serveur ?"),
  or about another place ("comment je valide ça sur Jira ?", "how do I merge this branch on GitHub?"), lets
  nothing through.

A refusal that says "ask Jean" also says how you give it: the key of the board on the task, or the command typed in a
terminal of your own, one that is no agent's session (a command run in Claude Code's or Codex's shell is a session's,
and is refused). `herdr-projects` is on no PATH of root's: from root's terminal of the machine the refusal's command is
`sudo -u <the board's user> -i <data folder>/bin/herdr-projects approve <id>`, and in that user's own terminal the same
full path without `sudo`. A quote of the board's words in a message (« … ») is read for the keys it names only.
The guard covers what the board shows and what it types to the coordinator. Out of it: the program's own chat that
the web board's dock opens, the screen of a program whose conversation the board cannot read (Copilot), and a session
that is not one of the board's coordinators. Under `no` the rules are as they were and nothing is held back.

## A session's approve that is refused

A session never says your yes: its `approve` of a risky task and its `approve --anyway` are refused, a task's agent's and
an ordinary session's, also when it passes on that you agreed. Under `approve.coordinator yes` the refusal gives it the way
that is left, for it to run itself, and tells it to ask you for no click and no command:
`herdr-projects coordinator --project <the task's repo> tell "<what waits, why, and your exact words if there are any>"`.
Your words passed on so are information: the coordinator checks and decides by its own rules.

A task's agent has this in its rules too, under that setting: when its work waits for the approval of another task, it
never asks you for it. It tells the coordinator of that task's repo, then stops as one that
[waits for someone else](waiting-for-you.md#waiting-for-someone-else); the coordinator can put its task
[after](after.md) the other one (`delegate <id> --after <the other>`), so that it goes on by itself. The agent of a task
autopilot added, which may only report, reports that wait, and its coordinator is told.

The refusal keeps your own way (your terminal or the board) for what the board keeps for you: a task with a point for
Jean or with no [risk review](risk-review.md) that lets a coordinator say yes, a plan or a pick, an agent's permission
prompt, a task stopped at its tokens, and a task autopilot added that changes the repo's own `.herdr-projects.json`
(`autopilot.repoFileWaits`). Under `no` every such refusal does.

## A session you talk to starts a task again

Under `approve.coordinator yes`, `tell` and `retry` of a task stopped at the review limit (`limite-revue`) also pass from an
ordinary session: a Claude Code you talk to, outside the board, that passes your answer on. The effects are those of a
coordinator's restart: its counts at 0, the restart kept on the task and told.

- **Once.** After it, a session's `tell` and `retry` at the limit are refused until you or a coordinator start the task
  again. So no session goes round without you.
- **Only these two, only at this limit.** Its `review`, `fix`, `approve`, `approve --anyway` and `finish`, a setting and a
  stop at a limit of tokens keep their rules. Under `no` a session is refused, as before.
- **Never a task's session**: its agent, its reviewer and what they run. The board looks at the pane, at the folder (a
  task's worktree) and at every process the command runs under, with the environment it was started with: a
  subprocess that hides its own, or works in another folder, is known by what started it.
- **In doubt, refused**: `claude -p` (Claude Code says that nobody is there: `CLAUDE_CODE_SESSION_ATTENDED=0`, seen
  2026-12-24 with 2.1.358), a command that no longer runs under its Claude Code, a session on another machine, a
  service, and Codex, which does not say whether someone is there.
- Its limits: a Claude Code that an agent opens through herdr, in a space that is no task's, cannot be told from yours,
  nor can a program that leaves its agent's processes on purpose and passes itself off as a Claude Code.

The refusal then gives the way that is left, for the session to run itself:
`herdr-projects coordinator --project <repo> tell "<what to do>"`. The repo's coordinator may start the task again.

## What is kept

Each approval by a coordinator is kept on its task, in `coordinatorApprovals` (`details` shows it): `at`, `by` (the
coordinator's name, or `coordinator` when asked from another machine), `anyway` and `risk` (the task's class:
`risqué`, `ordinaire`, or `inconnue`). A restart at the review limit is kept there the same way, with `what: relance` in place of
`anyway`; a session's has `by: session Claude <start of its id>`, its whole id in `session` and its `pane`. [`board.notify`](settings.md)'s command is run for it with
`HERDR_PROJECTS_EVENT` set to `approuvé par un coordinateur` and the coordinator, `--anyway` (or `relancé à la limite
de revue`) and the class in `HERDR_PROJECTS_TITLE` (a session's restart has the event `relancé par une session`); `bell` and `none` run nothing.
