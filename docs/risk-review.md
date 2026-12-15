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

## Jean's own points

Jean's rule (08/12/2026): a coordinator unblocks a risky task by itself unless a point touches what only Jean keeps. The
risk reviewer gives each finding a `category`, with its proof (a command it ran and what it showed):

| `category` | Means |
|---|---|
| `production` | a write or a delete in production outside the repo's migration command |
| `tiers` | a message to a third party, or a comment the client sees |
| `argent` | money billed |
| `commercial` | a commercial commitment |
| `regle-metier` | a business rule changed with no source from the client |
| `secret` | a secret or root access |
| `ecran` | a screen check Jean asked for |
| `aucune` | any other point: a test, a fingerprint to pin again, an order of work |

A point is Jean's when its category is one of his with its proof, or when its category is missing or unknown (a verdict
from before the categories). One of his categories with no proof is not his.

## Risks not handled

- **With a point of Jean's**: the task waits for Jean's yes. The approval message says « Point pour Jean (…) : … », and
  `board.notify`'s command gets it in `HERDR_PROJECTS_TITLE` with how Jean approves (the key of the board, or
  `herdr-projects approve <id>` in a terminal of Jean's own). Nothing goes back to the agent by itself.
- **With no point at all**: the board refuses the verdict and asks the risk review once more, telling it why. A second
  verdict with no point leaves no verdict: the task waits for Jean's yes, as for a point of his. A verdict with no point
  kept from before is Jean's too: its text alone says what is wrong (« Point pour Jean (point non classé) »).
- **With none of Jean's**: it is a failed review. It goes back to the agent by itself with its points, at most `review.rounds`
  times (`riskRounds` on the task), within `review.total`; each new commit is judged again. After that it waits at
  its yes, saying « Aucun point réservé à Jean ».

## Who may say yes

- Jean's own yes needs no risk review.
- A coordinator's yes in Jean's place (`approve.coordinator yes`) to a task that is not ordinary is refused unless a risk
  review ran on the commit that was reviewed, at `high` at least (`high`, `xhigh`, `max` or `ultra`), and either passed
  (`meets`) or found no point of Jean's. In that second case it takes `approve <id> --anyway --why "<reason>"`, with
  GitHub's checks not failed; the reason is kept with the yes (`coordinatorApprovals`) and told to `board.notify`. The
  refusal says why and what to do: the risk review runs again when the task comes back to its yes after more work
  (the board's `tell` command); otherwise the coordinator asks Jean.

A coordinator's own effort is set for its whole conversation (`coordinator.effort`), so it does not judge the risk
itself: it reads the verdict of the pass that did, at the effort that pass names.
