# A proof after a merge of main

A proof taken on a commit of the branch (the [fidelity QA](qa.md)'s verdict, [verify's output](risk.md)) still holds
after a merge of main that does not touch the branch's work. The board decides it from git alone: it never reads file
names in what the proof says.

## The rule

Let V be the commit the proof was taken on, and H the head.

- The branch's files are the ones it changed up to H, `git diff --name-only merge-base(main, H)..H`, and up to V
  (`merge-base(main, V)..V`): a commit of the branch after V, even one that adds a new file, makes the proof stale.
  Only changes from main to other files pass.
- What changed since is `git diff --name-only V..H`.
- It compares the content of the files, not the number of commits: commits of the branch that leave its files as they
  were at V (an empty commit, a change and its revert) keep the proof, as the code proven is the same.
- The proof holds when none of the branch's files is in what changed since. Otherwise it is stale.
- Always from V: after two merges of main, H is compared with V, never with the head between them.
- Paths are the ones git gives (`-z`, `--no-renames`, `--ignore-submodules=none`), the same on both sides, compared as
  raw bytes with no rewriting: a path with a space, in a folder, that starts or ends with a space, or that is not UTF-8
  is compared as it is.
- In doubt it is stale: V not under H, where the task lands not known, or a `git` that fails.

## Where it applies

- The fidelity QA: a conform verdict of V is kept for H when the plan is the same and the rule holds; `qa.command`
  runs again on H, and the verdict is kept only if it passes. `qa.keptFrom` is V. A kept verdict adds no comment
  on the pull request, and `qa/verdict.json` stays the one of V.
- verify's output: with no `<head>.json`, the newest `<commit>.json` of the branch counts when the rule holds for it.
