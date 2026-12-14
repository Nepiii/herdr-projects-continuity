# The gate

**The reviewer describes; the board decides.** The reviewer lists what is wrong, each finding with a severity. The
board then applies fixed rules: the work **passes** when no finding of its own is `major` or worse (`review.mustFix`).
Otherwise it goes back to the agent to fix, at most `review.rounds` times, and then waits for you.

## What the reviewer gives

No score and no merge advice. Every round it answers one fixed question, "Does the change do what the task asked?"
(`meets`), and lists its findings. Each finding has:

- a severity (below);
- a subject, and a [short title](titles.md) of it;
- where it is;
- a proof, in two parts: the command run or the action done (`ran`), and the result observed (`saw`);
- whether it was there before the task (`preexisting`);
- the earlier finding whose fault it takes up (`repete`), when there is one.

The severity says what the fault does:

| Severity | Means |
| --- | --- |
| `critical` | only one of four: a fault a user would hit in ordinary use; data that is lost or wrong; something unsafe; a requirement the task states plainly that is not built. A missing picture, a line of a document, or proof that cannot be had on this machine is not critical |
| `major` | a real fault in an unusual case; a claim that is not proven (a fix not shown to work, a test that cannot catch its bug); a document that states something false |
| `minor` | correct but could be better: wording, naming, a small inaccuracy, a narrow gap |
| `trivial` | a note; nothing to do |

## The board's rules

- **The reviewer's own findings decide.** `meets: false` adds a critical finding of the board's own ("The change does
  not do what the task asked") when no finding the reviewer listed counts, and in the case of the next rule. Beside
  real findings, the board adds nothing else. (That line used to be 67 of 292 findings, and 28 of 76 failed rounds had
  no critical finding of the task's own.)
- **A finding with an empty proof is set aside**: no proof, blank words, or a list or object of nothing else. It holds
  nothing back and counts as no round, and the comment on the pull request lists it under "Écarté, non prouvé". A review
  with nothing but such findings passes when `meets` is true. `meets: false` never passes because findings were set
  aside: the board's own critical finding is added. A proof in another shape (free text, one part missing, other keys)
  counts. A pre-existing finding stays a note. (In a look at a plan nothing is set aside; a critical finding with an
  empty proof counts as major.)
- **A pre-existing finding never sends the work back**, and never becomes a task. A round whose findings are all
  pre-existing passes, whatever `meets` says. The review lists them as `pre-existing`, the agent is told to leave them,
  and nothing else is done. Add a task yourself for one you want fixed.
- **Pass:** no finding of the task's own at or above `review.mustFix` (`major` by default). A pass is what "may merge"
  means everywhere: a task with `merge.by: itself` merges ([merging by itself](#merging-by-itself)), an approved merge
  that was repaired goes through, and the board says `Pass`.
- **After a pass**, the [fidelity QA](qa.md) runs; its verdict is information and holds nothing back.
- **Fail:** the work goes back to the agent by itself, at most `review.rounds` times. Findings at or above the gate are
  sent as required, the rest as optional. When the cap is reached and it still fails, it stops and waits for you. With
  a fallback agent set (`worker.fallback`), the next agent on that list takes over first, with the open findings and
  rounds of its own ([the fallback agent](fallback.md)).
- **From the second round on**, the reviewer gets the earlier findings and only checks that each is fixed and that the
  fixes broke nothing. It may add a new finding only if it is critical, with proof, or marked `repete`. Anything smaller it notices late is
  left out (a pre-existing fault is still noted). A reply from you starts a full review again, except after pull
  request feedback: that review still gets the earlier findings.
- **A fault that comes back changes the method.** The reviewer marks a finding `repete: F<n>` when it takes up the fault
  of an earlier finding of the task: the same fault, or another case of the same family. A family is a chain of such
  marks; only findings at or above the gate count, once a round. The first time a family comes back, the agent must
  write a property test that fails on the fault before it fixes it. From its second reprise, the agent is told to change
  the structure instead of adding one more case (normalize the input once where it enters, accept only a closed list of
  forms, or reduce the scope), with every form of the family the task's reviews named, each subject whole with its
  proof: a form is a finding as one review saw it, so the same id and subject seen again with another proof is one more
  form. Two forms are told apart by the print of the whole proof, never by a cut text: a proof cut short when the verdict is
  read keeps that print (`proofSum`) and the whole proof (`proofWhole`). Two forms whose lines would read the same
  each show the words of their proof around the first character where they differ. The forms are read from the whole history of the task's reviews when the findings are sent, a review saved
  before this rule included. From its third reprise, nothing goes back by itself, in every mode (`review.rounds 0` too): the task stops
  under `limite-revue` with that reason (`the fault of F4 came back 3 times: …`). A restart is taken only with a
  reduced scope or a question, given as its note (`herdr-projects retry <id> "<the scope, or the question>"`), from
  you or from a coordinator under `approve.coordinator yes`; `retry`, `Ctrl+R` or a fix sent with no note are refused.
  A reply to the task is taken as that note. The note's meaning is not read. The stop is a field of its own on the task
  (`familyStop`), which no poll, sync or other stop writes over. The guard is in the two steps every path to the agent
  ends in: the start of its program (a delegation, a restart, a reopening here or from another machine) and a text put
  in its pane. Only the restart with its note takes it away. It marks the stop in one write that looks and takes under the
  task's lock (of two restarts of the same stop the first note wins, the second is refused), and the stop goes only
  once the note has reached the agent: meanwhile a reopening, here or from another machine, starts nothing. A note that
  does not reach it (herdr cut off) leaves the stop on and the task as it was, never shown as at work, and the same
  restart can be made again. Only one who may approve the task
  lifts it (you, or a coordinator under `approve.coordinator yes`), whatever the task's stage.
  Main is only tried, never merged in, and a conflict with it is noted and waits for the restart. The family's next reprise stops the task again: the count is read from the task's reviews, and no restart sets it
  back. A token limit reached at the same review, exactly at it too, never ends a report whose review still holds it
  back: it waits under that motif, or with its findings kept.
- **Rule → control.** "A family back a second time changes the structure; a third time stops the task" is held by
  `tests/gate_rounds/reprises.rs`: it replays a real loop of ten rounds (a finding at its sixth reprise) and fails if
  any send-back of a family at its second reprise or more lacks the change of structure and its forms, or if one at its
  third goes back by itself.
- **A `repete` that names no earlier finding of the task is refused**, the whole verdict with it: the review starts over
  once, its reviewer told why; refused again, it fails. Null or blank counts as such a mark; left out, there is none.
- **After a review that passed**, the next review reads only what changed since: it is told the commit that review
  passed on and `git diff <that commit>..HEAD`. When a merge commit lies in between (main was merged into the branch),
  that diff would hold main's own changes, so the whole change is reviewed, as before.
- **`review.total`** (`6`) caps the rounds that go back by themselves, all reasons together: findings, a failed check,
  GitHub's checks, pull request feedback, a conflict with main. `review.rounds` still holds for each reason. Your reply
  from the board or your own terminal sets the per-reason counts to 0, never this one; your `retry`, `approve
  --anyway` and a new delegation of yours start it again. From an agent's session neither does, nor does a text typed in a task's pane ([who speaks](who-speaks.md)). A fallback agent taking over counts as one round, whatever it takes over for (its provider down, out of allowance, its rounds used up). It does not take over when its turn would be the last one: the failed round counts and the task stops. At the cap nothing more goes back by itself, the fallback
  agent does not take over, and the task waits for you (an approved merge being repaired fails with the same reason) with the reason (`6 automatic rounds reached: 3 review, 2 failed check, 1 conflict
  with main (review.total)`). Each round past it is one you send. A count that cannot be read is at the cap.
- **The limit, `limite-revue`.** At `review.total`, or when the fallback agent has used its own rounds up, the task stops
  under this [motif](waiting-for-you.md#the-motif-of-a-wait), which only the board sets (`blocked.motif` of the task).
  Its line gives the rounds by reason, `board.notify` tells you (`needs you`), and the other tasks go on. Your
  `herdr-projects retry <id>` sends what is open to its agent with every count at 0; `approve --anyway` merges it.
  A session's `tell`, `retry`, `fix` or `review` is refused, also where nothing says who it is, and an autopilot wake starts nothing of it again; a coordinator's pass as yours only under `approve.coordinator yes` ([who speaks](who-speaks.md#a-coordinator-says-your-yes)). A report
  whose review still fails there is not done: it waits the same way.
- **`review.rounds 0`** sends nothing back by itself: findings wait for you (`Ctrl+R` sends them). The review is still
  judged at `review.mustFix`, and a failed one never merges by itself.
- **`review.timeout`** (`20m`, or `none`) is how long one review may take: past it the review fails (`review timed out
  after 20m (review.timeout)`) and goes on as any failed review does. `limit.time` is another thing: it stops any run,
  the agent's too, keeps its work and waits for you ([limits](limits.md)).
- **A review that ends without a verdict** (it timed out, the reviewer exited or its terminal closed, its verdict was
  not valid) shows the reviewer's last screen in the failure: its last 8 lines, read before its tab closes. A dialog
  that stopped it (one herdr did not report as a dialog) is there to see, before you retry.

Findings below the gate still show on the review page, in the task panel and in a comment on the pull request, marked
as not required.

## Merging by itself

By default, finished work waits for your yes (`merge.by: you`). With `merge.by: itself` it merges by itself the moment
it is green.

```
herdr-projects set merge.by itself                  every task
herdr-projects set merge.by itself --repo <name>    one repo's tasks
herdr-projects set merge.by itself --task <id>      one task (or: delegate <id> --merge.by itself)
herdr-projects unset merge.by                       take the choice back
```

Or tell the Coordinator "auto-merge this one" or "always auto-merge". The task panel shows it as `Merge`.

### What "green" means

The check passed, the review passed the gate (or the task is not reviewed), the branch is up to date with main with no
conflict, and the pull request has no failed check or requested change.

### Only the reviewed commit merges

The board remembers the commit the review saw and merges exactly that. A commit that reached the branch or the pull
request afterwards stops the merge, and is checked and reviewed first. (GitHub, asked right after the board's own push,
may still name the commit before it. That is not such a commit: while the branch at the remote is the reviewed one, the
board asks again.)

### Main moved since the review

The task catches up and merges, with nobody asked. The board merges main into the branch itself and runs the check on
the result.

- Clean merge and the check passes: the review still stands and the task merges at once. Such a merge of the board's
  own counts as reviewed. Any other new commit does not.
- The merge conflicts, or the check fails after it: the task goes back to its agent to repair. What the agent made of
  it is reviewed before it may merge, the conflicts it resolved included.

### One at a time

Every merge moves main under the tasks behind it, so a repo's tasks merge in a line: one catches up, is checked and
merges, then the next, in the order they became ready.

- A waiting task says `Waiting to merge: <id> goes first`.
- It is not brought up to date before its turn, so it catches up once, not once per merge ahead of it.
- A task that must be reviewed again leaves the line, and joins it again after.
- The line moves with the board closed too.

### What still stops and asks you

- a review that still fails the gate after its rounds;
- checks on GitHub that still fail after the rounds, or never finish (`merge.checks`);
- a merge that failed;
- a login, a question or a permission request from the agent;
- a checkout of yours on another branch;
- **a task you stepped into after it asked you** (a reply to its agent, a turn in its terminal, stopping it or
  delegating it again) asks you again too, once. `set merge.by itself --task <id>` on that task says you do not need
  to be asked. One you stopped or delegated again while it still worked was not asking: its new round is checked and
  reviewed again, and merges by itself when it passes.

Sending the board's own words back to the agent (the review, or what went wrong: `Ctrl+R`, `review`, `fix`) is not
stepping in. You added nothing of your own, the repair is checked and reviewed, and it merges by itself when it passes.

An older version did count that as stepping in, and left such tasks waiting for a yes. Such a task is let go only where
the board can prove it from what its agent was told: its task once, before any review, and since then nothing but
reviews of its own, letter for letter as the board words them. With anything else in that conversation (a failure's
details sent back included: they are not kept, so they cannot be told from words of yours), or a conversation the
board cannot read (only Claude Code's can be), the task asks you once more. A hold made after the board stopped
counting a send-back is never lifted this way.

### It counts from the moment you change it

Also for tasks under way.

- **Turned on:** a running task merges when it turns green, and a green task already waiting for your yes merges at
  once. Turned on for every task, that is every such task: look at what is waiting first.
- **Turned off:** a task waiting to merge by itself (for GitHub's checks or a merge queue) goes back to waiting for your
  yes. So does one whose merge the board had started but not yet made: the setting is asked again right before the
  merge.

### A repo cannot switch it on for itself

A repo's own committed file cannot turn this on. `"land": "auto"` in `.herdr-projects.json` used to; that file now holds
seven facts only ([settings](settings.md)). So code an agent writes can never make its own work merge unasked. To merge
by itself in one repo, say so yourself: `set merge.by itself --repo <name>`. `show <id>` says what a task really runs
on, and where each value comes from.

## When the agent stops with an error or a question

- **An error, a usage limit, a cut-off or a refusal** is saved as "Agent stopped" with the real text. A provider error
  that passes by itself is retried first ([a turn cut off by the provider](provider-errors.md)).
- **A login error** makes the task "Needs a login", and that comes first. Older failure details are not sent, and
  pull-request feedback does not wake the agent, until you have logged in and then replied, pressed `Ctrl+R` or typed
  in the agent's terminal.
- **A question.** A turn only waits on you when the agent ran `report … --state blocked`. A final message that merely
  ends in a question goes on to check and review, and you still approve at the end
  ([an agent that waits for you is not finished](waiting-for-you.md)).
