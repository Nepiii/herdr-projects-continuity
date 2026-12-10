# The fidelity QA

After a review that passed (and where `review.when` is `never`), the board starts one more agent: the fidelity QA. It is
neither the author nor the reviewer: an agent of its own, in a tab of its own (`QA`), with a fresh conversation, on the
reviewer's program and model. It holds the work against [the task's plan](task-document.md) and writes a matrix.

**Its verdict is information, never a block.** The review already judges the ticket criterion by criterion. Whatever the
QA finds, its verdict and its gaps are joined to the task and to the pull request, and:

- nothing goes back to the agent because of it;
- a task that merges by itself (`merge.by itself`, ordinary) merges as it would without it;
- `approve` asks for no conform verdict; a risky task waits for Jean's yes as before ([the class of risk](risk.md));
- `approve --anyway` is only for a review that failed or GitHub's checks that failed.

## The verdict

- The QA lists each element of the plan (`CSn`, `EXn`, task, acceptance criterion of an execution ticket) with its proof
  and a status: `conforme`, `manquant`, `différent`; and each file of the diff with the element that justifies it.
- A gap is a criterion of the ticket that fails or has no proof (an element that is not `conforme`, or has no proof),
  or a file no element justifies (« hors plan »). No gap at all is conform. The QA gives no overall answer.
- A gap of documentation, of the plan's own words or of method, where no criterion fails, is a note (`notes`): kept in
  the verdict, on the task and in the pull request's comment (« Remarques, sans effet sur le verdict »).
- A file cites rows of the matrix: a row's id or its words. Anything else it names (a decision of the repo such as
  `D-2026-11-25-ln10`, a section of a spec such as `E26`) is no citation, and a file that cites no row is « hors plan »;
  so is one where the QA wrote « hors plan », wherever in its list. A row that is not in the plan, or a list that leaves
  out a file of the diff, or a `CSn` or `EXn` the plan names, or that is malformed, is no verdict: the QA is asked once
  more.
- No verdict at all (asked twice for nothing readable, the plan could not be read, `qa.command` gave no answer) is said
  on the task (`qa.error`) and in the approval message; the work goes on all the same.
- A verdict is for one commit: a new commit is held against the plan again after its review. One exception: a conform
  verdict stands after a merge of main that changes no file of the branch ([a proof after a merge of main](proof-after-merge.md)),
  with the same plan, and once `qa.command` passed again on the new head. `qa` then has the new `head` and, in
  `keptFrom`, the commit the QA saw.
- It is kept in the task's artifacts (`qa/verdict.json` with the head, `qa/matrice.md`, `qa/plan.md`), on the task
  (`qa`), and as a comment on the pull request (tried three times; one that could not be posted is said on the task as
  `qa.commentError`). The approval message says how many gaps it found.

## The plan

- The plan must have the fingerprint it had when the task was added, or differ only by `Amendement A<n>` blocks added at
  its end. Anything else is the gap « plan modifié ». A block starts at a line `Amendement A<n>` (a heading or not); a
  heading of its level or above that is no amendment is a change of the plan.
- A plan outside the repo is read as the branch holds it: the copy a proposition adds (named as the plan, or `prd.md`;
  with none, it has no verdict), or the copy a build started from, which it may not take away.
  A build that started from no copy: on disk.
- Without `--plan` it is the pull request's description, or the task's own; the verdict says so.
- A proposition is held the other way: the PRD against its design, tasks and frozen tests. `qa.command` does not run.

## `qa.command`

On a build whose plan has criteria (`CSn`), once the matrix has no gap, the repo's `qa.command` runs in the worktree with
two arguments: the plan and the matrix. Exit 0 is conform, 1 is a gap; anything else (2, a command that is not there, one
stopped at `check.timeout`) is no verdict. None of it blocks. Set it with `set qa.command "<command>" --repo <repo>`; the
repo's own file cannot, as it can be changed by the work it judges.
