# The risk review

Jean's rule (10/12/2026): a risky task is judged at a high effort before anyone says yes to it. A task is risky when its
[class of risk](risk.md) says so: a migration, the paths of `.risk-paths`, production, money billed, a message to a
client.

## What runs

When a risky task has passed its review (and the [fidelity QA](qa.md)) and is about to wait for its yes, the board starts
one more pass of the reviewer's program: the risk review. It looks at the criteria that made the task risky, and only
at them, at the effort `reviewer.riskEffort` (`high` by default). It gets a tab of its own (`Risk review`).

- An ordinary task has no risk review: its review keeps `reviewer.effort` (`default`), and nothing slows it down.
- The main review of a risky task keeps `reviewer.effort` too: only the risk pass runs at the higher effort.
- A program that does not take the level asked runs at its own default; the verdict then says `effort default`.

## Its verdict

Kept on the task as `riskReview`, for one commit: `head`, `meets`, `text`, `findings`, `effort` (the level it really ran
at), `by` (its program). A verdict that could not be had keeps `error` instead. A new commit is judged again.

- `herdr-projects details <id>` shows it as `riskReview`, beside `risk`.
- The approval message, and what `board.notify` and the coordinator are told, say it in one line: « Revue du risque
  (effort high, codex) : risques maîtrisés. … », or « risques NON maîtrisés », or « pas faite sur ce commit ».

## Who may say yes

- Jean's own yes needs no risk review.
- A coordinator's yes in Jean's place (`approve.coordinator yes`) to a task that is not ordinary is refused unless a risk
  review passed (`meets`) on the commit that was reviewed, at `high` at least (`high`, `xhigh`, `max` or `ultra`). The refusal
  says why and what to do: the risk review runs again when the task comes back to its yes after more work
  (the board's `tell` command); otherwise the coordinator asks Jean.

A coordinator's own effort is set for its whole conversation (`coordinator.effort`), so it does not judge the risk
itself: it reads the verdict of the pass that did, at the effort that pass names.
