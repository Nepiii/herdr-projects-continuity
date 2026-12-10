# The class of risk

Before a task may merge, at the head that was checked and reviewed, the board computes its class: `risqué` or
`ordinaire`, with the criteria that made it risky. An ordinary task goes on as `merge.by` says. **A risky task stops at
`approval`, whatever `merge.by` says, until you run `herdr-projects approve <id>`.** No model is asked. Autopilot never
says that yes, also under `autopilot.approve yes`.
That yes is yours only ([who speaks](who-speaks.md)): `approve` from an agent's session, or the coordinator's, is
refused for a risky task, and for one whose class is missing or cannot be read; from your own terminal or a key of the
board it passes. Under `approve.coordinator yes`, which only you set, a coordinator's passes too, also in an autopilot
turn; a task's agent or reviewer stays refused, and each such yes is kept on the task and told to `board.notify`
([a coordinator says your yes](who-speaks.md#a-coordinator-says-your-yes)).

- The class, its criteria, its head and where its proofs are stand on the task: `details` gives them as `risk`.
- Before it waits for a yes, a risky task is judged by a [risk review](risk-review.md) at a high effort; a coordinator's
  yes needs that verdict.
- It is computed again when the head changes, and at the very head that merges. A yes stands
  for the criteria it was given to, with the whole of what they say (a draft's every field, not its `objet` alone; a file's
  content, not its path alone): it
  holds when the head moves (main merged in) and adds none, and you are asked again
  when one is new or says something else.
- Right before the class at the merge, `origin/main` is read again at the remote. When that fails the task is risky and
  nothing merges, also under a yes given before.
- [`board.notify`](settings.md)'s command gets the criteria, the proofs' paths and the `approve` command in
  `HERDR_PROJECTS_TITLE`; the task's own line says them too.
- **What is missing or cannot be read makes a task risky**, and the criterion says what it was: no declaration, an
  unknown line in it, no plan, no section, no output of `verify`, no register, a change git cannot list.

## The declaration: `.risk-paths`

A file at the repo's root, read at `origin/main`, whatever origin's default branch is (in a repo with no origin, on the branch your checkout is on):

```
# a comment
acme-gateway/
lib/guard.mjs
@montants lignes compte,mois
@vide sansValidation ligne touchée sans validation
@tiers docs/rules/TIERS.md envois
@verify ~/.local/share/qa/my-repo/outputs
@proposition changes/
```

| Line | Means |
|---|---|
| a path | a file or folder of the repo: a change that touches it is risky (a moved file counts by both its names). No `*` |
| `@montants <list> <column>[,<column>…]` | the amounts count: the plan's list, and verify's replay in its list `<list>`. The columns name a row, in the plan's table and in each row of the replay |
| `@vide <list> <words>` | verify's list `<list>` must be empty: each of its items makes the task risky, said with `<words>`. A line for each |
| `@tiers <path> <list>` | what third parties receive counts: the plan's table against the register at `<path>`, read at `origin/main`, and verify's drafts in its list `<list>`, a last word with no `/` and no `.` (otherwise the whole rest is the register, in the older form) |
| `@verify <folder>` | where verify's outputs are on the board's machine: absolute, or from `~/`. Required by `@montants`, `@vide` and `@tiers` |
| `@proposition <path>` | what a proposition may touch; a line for each |

A repo without it: every change is risky. So is a change that touches it, except the first declaration of a repo, alone
in its change and readable. A file with no line declares that no criterion applies. The words of a criterion (its lists,
its columns) are the repo's own, written there: the board knows none of them.

A declaration in the older form, `@montants` alone or `@tiers <path>` alone, is read as it was with the words of the
board's machine: a private file, `~/.config/herdr-projects/risk-words.txt` (`HERDR_PROJECTS_RISK_WORDS` names another
one), outside every repo. It holds a `@montants <list> <column>[,<column>…]` line, `@vide` lines (an older `@montants`
brings them too) and `@brouillons <list>`, the drafts' list of an older `@tiers`. Without that file, or without the line
an older line needs, the declaration cannot be read: every change of that repo is risky.

## What the plan must hold

The task's [document](task-document.md), read at the head. A task without `--plan` has none of this, so it is risky
where these criteria are declared. Each section is there once, and holds only what is below.

- `### Liste avant/après des montants`: the line `aucun montant ne change`, or a table with the columns `@montants`
  names (`Compte`, `Mois` in the example, in any case), then `Montant avant` (or `Avant`) and `Montant après` (or
  `Après`), a row for each amount; an empty amount is one that appears or disappears. A list that is not empty is risky.
- `### Ce que reçoit un tiers`: the line `aucun envoi, brouillon, fichier ni écran pour un tiers`, or a table with the
  columns `Flux`, `Champ`, `Valeur` (and `Source`). It is risky when, for a flow it names, its rows are not those of the
  register (`Source` is not compared), or when the register has no such flow.
- The register: tables with those same columns.

## What verify gives

`<folder>/<head>.json`, one file for each head. With none for the head, the newest one of an earlier commit of the
branch counts when it still holds after a merge of main ([a proof after a merge of main](proof-after-merge.md)); when it
does not, the criterion says it is stale (`périmée`), and the task waits. A part that is not there was not computed, which is not the same as empty:

```json
{
  "lignes": [{ "compte": "C1", "mois": "2026-08", "avant": 100.5, "apres": null }],
  "sansValidation": [],
  "envois": [{ "objet": "…", "verdict": "conforme" }]
}
```

With the declaration above, `@montants` reads `lignes` (the columns it names, `avant` and `apres`), `@vide` reads
`sansValidation`, `@tiers` reads `envois`. Risky: amounts that are not the plan's list, an item in a list that must be
empty, a draft whose `verdict` is not `conforme`. A row without its names or its amounts, a draft with no `objet` or no
`verdict` cannot be read. A task made risky by these has its [choices](choices.md) set
`To confirm`.

## A proposition

A task added with `--proposition` is never risky for what its plan says: the class is its build's. A change outside the
`@proposition` paths goes back to its agent as a failed check does; with none declared, any change does. So does one
whose path is declared no more when it would merge. In a repo with no readable
declaration it waits for your yes.
