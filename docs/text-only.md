# Only the pull request's text changed

A repo's CI may refuse a pull request for its description alone. The agent then corrects the text (`gh pr edit`) and
finishes again with no new commit. The board does not check or review that same commit a second time.

## What is kept

The check, the review, and the verdicts of [the risk review](risk-review.md) and [the QA](qa.md) for that commit. The
task's line says so: `Waiting for GitHub checks · 0 of 1 passed · check, review 1, QA kept: same commit, main and
settings, only the pull request's text changed`. The review in the task panel says it too.

All of this must hold, or everything is done again as after any other turn:

- GitHub's checks failed on this very commit, and that is what the agent was sent or what the board had found;
- the files are those the last check passed on, nothing is uncommitted, and the branch is on the same commit;
- main, fetched just now, is the one that check ran with;
- the check's command, its shorter form, every `check.*`, `review.*`, `reviewer.*` and `qa.*` setting, `workspace.setup`,
  and the task's title, description, plan and automatic choices are the same;
- the last review passed with a verdict, and the risk review did not find the risks unhandled;
- the repo has a check (`check.command`), its work is reviewed, and GitHub's checks are looked at (`merge.checks`);
- the agent's program has the guard of the board's own folder (Claude Code). For another program, such as Codex, the
  board cannot tell that its guard is on, so all is done again.

What was verified is `verified` in the board's own record of the task, which that guard refuses to the agent. The files
and main are read again from git each time. As everywhere the guard stands, it does not see a program of the agent's own
that writes there ([the guard for Codex](codex-guard.md) says what it misses).

The check on main after the merge is not skipped for such a round ([the check on main](main-check.md)): its proof lives
in the memory of the runner that checked.

## GitHub must still be green

Nothing merges on what was kept alone. The failures of before the correction are neither a pass nor a new failure: the
board waits for GitHub to run them again. Green, an approved merge goes on by itself, and a task that waits for your yes
asks for it. Red again, the new failure goes to the agent, within `review.rounds`.

**GitHub starts nothing**: after five minutes the task says so and waits for you. GitHub runs a workflow for a corrected
text only when it lists `edited` in its `pull_request` types. What works on the same commit is to close and reopen the
pull request: `gh pr close <number>`, then `gh pr reopen <number>`. `gh run rerun` may read the old text again (it
replays the event of the first run), and a new commit has everything checked and reviewed again. Once the checks are
green, the task goes on by itself.
