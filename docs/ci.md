# CI: what a pull request waits for, and where macOS checks

**A pull request merges on one job, `check`, on Linux. macOS checks each version after the merge, and a failure
there holds back only that version's macOS files.**

## On GitHub's own runners only

**Every job runs on one of GitHub's own runners (`ubuntu-latest`, `macos-latest`), never on a machine of ours.** The
repo is public: a pull request from a fork runs its code on a runner GitHub throws away, with a token that only reads
and no secret. A step of `check` fails a workflow whose `runs-on` names a self-hosted runner, and
`tests/install/ci_workflows.rs` checks every workflow and action. The install reports a machine sends
(`install-report.yml`) carry the version and the outcome only, never the machine's name nor what failed.

## On a pull request: `ci.yml`, Linux only

`.github/workflows/ci.yml` runs the whole check (`npm run check -- --all`) on every pull request and every push to
main, on `ubuntu-latest`. Its one job, `check`, is what the board waits for before it merges: the
board waits for the jobs of the workflows of main that run for the pull request
([how-work-gets-done.md](how-work-gets-done.md#githubs-checks-must-pass-first)), and no other workflow runs for one.

## After the merge: the macOS check, on each version

Each merge of delivered code becomes a version, tagged by `tag-release.yml`, which starts `release.yml` with the tag
([releases.md](releases.md)). `release.yml` does each platform on its own:

| Jobs | Where | Waits for |
|---|---|---|
| `linux <target>` (2), then `linux publish` | `ubuntu-latest` | nothing of macOS |
| `macos missing`, `macos check`, then `macos <target>` (one for each file the release lacks), which attaches its own file | `macos-latest`, `macos missing` on `ubuntu-latest` | the macOS check passing on the tag; never the other target |

`macos check` runs the test areas whose behaviour differs on macOS (the list and why each is there: the top of
`release.yml`). The Linux files are attached to the release as soon as they are built; each macOS file, with its
`.sha256`, once the macOS check passed and that file is built. A target that fails, or that GitHub never gives a runner,
holds back only its own file. A run again (`only: macos`) builds only the files the release lacks and never writes over
one that is there; with none lacking, it checks and builds nothing.

- **The macOS check fails**: the version has no macOS file. A Mac stays on the version before; Linux machines install
  this one; merges go on. The Mac's board writes a line in its `keeper.log` (`install v1.2.51 has no macos file: son run de
  release a échoué (macos check) : <url>`) and tells the coordinator `TELL_PROJECT` names, once for that version
  (`Outillage : la release v1.2.51 n'a pas de fichier macos, …`). The next version that passes brings the Mac up to date.
- **A run never ran**: a Mac's board starts `release.yml` again (`only: macos`) for each version without its file, of
  the 30 newest, at its next install run, with no one doing anything. So every version gets its macOS check and its
  macOS files, not only the newest.

What the Mac's board does is `scripts/install-release.sh` (the details: [releases.md](releases.md)).

## Tested

- `tests/install/ci_workflows.rs`: the repo's own workflows, read as the board reads them. A pull request runs
  `ci.yml`'s `check` only, and nothing that needs macOS; in `release.yml` only the macOS builds wait for the
  macOS check, and none waits for the other.
- `tests/install/release_macos.rs`: the shell of `release.yml`'s own macOS steps, run with a fake `gh`: one target
  published with the other cancelled, a run again that adds only what is missing, a file never there without its
  `.sha256`, a dry run that attaches nothing.
- `tests/install/install_release_missing.rs`: `install-release.sh` with a fake `gh` that runs its own `jq` filters on
  GitHub's JSON, for each release without this machine's file, not only the newest: waited for while its run goes on, told once when a
  job of its platform failed, started again when its run never ran (3 times at most, then told).
