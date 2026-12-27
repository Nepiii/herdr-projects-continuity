# Releases: every merge published and installed by itself

**A merge on main that changes delivered code becomes a new patch version, is published, and is installed on Jean's
VM and Mac, with no one doing anything.** A machine that is off gets it when it is back. A failure fails a job on
GitHub (`install-report.yml`) and is a line in that machine's `keeper.log` and an event in its measures.

## The version

`.github/workflows/tag-release.yml` runs `scripts/tag-release.sh` on every push to main. It works on main's tip, and
**it never pushes on main**: main is protected, every commit there needs the `check` job, and a commit made by the
workflow has none (it was refused from 10/12/2026 to v1.2.58). The newest release is the highest tag `v<x.y.z>`;
main's `Cargo.toml` and `herdr-plugin.toml` keep the version a pull request last gave them, often older: so
`bin/run.sh` downloads the newest release, not that version, and a `git pull` brings no program.

- **The manifests' version is above every tag** (a pull request raised it): the tag `v<version>` is put on the tip.
- **Else, delivered files changed** since the commit of main the newest release was built from: that release's patch
  number goes up by one (1.2.57 → 1.2.58) in `Cargo.toml`, `herdr-plugin.toml`, `Cargo.lock` (the workspace's own
  crates) and `package.json`, in a commit `Version 1.2.58` on top of main's tip, with the merges it holds. Only the tag
  `v1.2.58` points at that commit: main never gets it. The release is built from the tag, so the program says 1.2.58.
- **Nothing delivered changed** since: nothing is done. Not delivered: `docs/`, `tests/`, `.github/`, `scripts/`
  (but the linker's, `scripts/ld/` and `scripts/linker.sh`), the `.md` files of the top folder, `package.json`,
  `LICENSE` and the repo's own settings files. A `.md` file inside the code is delivered.

Then it starts `release.yml` with the tag. The tag is pushed with the workflow's own token, which starts no workflow:
no loop. A tag is never moved nor written again: of two runs that make the same tag, one wins, and the other starts
again from the tags as they are then, so a merge it held but the winner did not gets the next version.

When the two manifests do not give the same version, nothing is tagged and no release starts: the run fails and lists
both. Each is read as TOML, never as a line of text. `package.json`, which only runs the tests, is not compared.

By hand, as before: push a tag yourself, or start `release.yml` from the Actions tab with a tag (and `dry_run` to
build without attaching). When the tag is made but `release.yml` could not be started, the run fails and says so.

## The release

`release.yml` builds the four files and their `.sha256`, each platform on its own: the two Linux files are attached as
soon as they are built, each macOS file once the macOS check passed on the tag and that file is built, without waiting for the
other ([ci.md](ci.md)). A new release is made with the first files done, so it is never seen empty; the
others are added to it. A run again for macOS adds only the files that are missing. A version whose macOS check failed has no macOS file.

## The install

**Each machine's board installs the newest release by itself, as the board's user, with no root.** A timer runs
`install-release.sh` every 15 minutes and 2 minutes after the machine starts (on the VM, a quarter hour missed while
it was asleep is run at once on waking; on the Mac, launchd runs a missed interval on waking). So a release reaches each machine within 15 minutes, and a machine that was off gets
the newest one when it is back: no release is lost.

- On the VM: a user systemd timer, `herdr-projects-update.timer` (linger is on: it runs with no one logged in).
- On the Mac: a LaunchAgent, `herdr-projects.update` (it runs while its user is logged in). The script touches no
  other LaunchAgent: one an older install made under another label is unloaded and removed by hand, once
  (`launchctl bootout gui/$(id -u)/<label>`, then its plist in `~/Library/LaunchAgents`).

Each run, `install-release.sh`:

1. takes the newest release that holds this machine's file (`herdr-projects-<os>-<arch>`); installs only a newer
   version, never an older one, and does nothing when that one is there;
2. downloads the release's file for the program the launcher runs, and its `.sha256`, with the board user's `gh`;
3. checks the checksum;
4. keeps the program as `<program>.avant-v<version>` (never written again once there);
5. runs `herdr-projects update <version>` from that download;
6. checks that `herdr-projects version` says that version and that `herdr-projects list --json` works;
7. if 5 or 6 fails, puts the kept program back (and its version in `<program>.version`), and fails.

**The script keeps itself up to date.** Each run (but a `rollback`) ends by comparing the copy the timer runs
(`bin/install-release.sh` in the data folder) with `scripts/install-release.sh` at the tag of the version that runs, not
main's: an update brings its own script, and an older copy on a board already up to date is caught up.

- The new file is checked (`sh -n`) and put in place by a rename: the run going on finishes on the old one, the next run
  uses the new one. The timer and its settings (`REPO`, `TELL_PROJECT`) are not touched.
- It cannot be fetched, or is not valid: the script there stays, a line in `keeper.log` says so, the next run tries again.
- After a `rollback`, the next run updates as before; one that stays on the older version takes that version's script, as
  the program did. The script of a version from before scripts replaced themselves is
  never taken: it would never be replaced again.
- A change to `scripts/` alone makes no release (above): it reaches the machines with the next one. A copy of main's put
  there by `install-updater.sh` lasts one run only, so an urgent correction needs a release (push a tag, above).

A release put in place and taken out again (step 7) is written in `install-taken-out` in the data folder and not tried
again as the newest: the next try is the next release (or `install-release.sh <version>` by hand). A download or a
checksum that failed (the network down, GitHub away) is tried again at the next run.

**A failure is seen on GitHub and on the machine.** Each try is a job on GitHub, `install-report.yml` ("Install
1.2.46: installed", with the version and the outcome only: the repo is public, so the machine's name and what failed stay in its keeper.log), started with the board user's `gh`: it fails when the install failed. Each outcome
is also a line in `~/.herdr-projects/data/keeper.log` (`… install
installed 1.2.46 (was 1.2.45)`, `… install failed: … put back 1.2.45`) and an event in the board's
[measures](measures.md), `installed` or `install-failed`. When a machine is still 2 releases or more behind the
newest, it tells the coordinator of the project `TELL_PROJECT` names (`herdr-projects coordinator --project <project>
tell "Outillage : …"`), once for each newest release; with no project named, nobody is told and `keeper.log` says so, once; a project named later is told then. What each run printed is in `install-release.log` in the data folder.

**A repo whose newest release can no longer be read** is never "nothing to do": the run fails, and the same
coordinator is told once (`Outillage : le board de … ne sait plus lire la dernière release de o/r (dépôt archivé)`),
again only if it happens after the repo was in order. Archived, renamed or gone (404): at the first run, since GitHub
still serves an archived repo's old releases. No answer (network down, `gh` logged out): after 12 runs in a row.
The way out: run `install-updater.sh` again, below, which writes the right repo in the timer.

**Each release without this machine's file**, of the 30 newest (a platform is published on its own; every one is
seen to, not only the newest):

- its `release.yml` run still waits or runs: nothing, the next run looks again;
- a job of this machine's platform failed in it (on the Mac: the macOS check or the build of its own file): a line in `keeper.log` and
  the coordinator told, once for that release (`Outillage : la release v1.2.51 n'a pas de fichier
  macos, …`);
- no run waits and none failed (a run that waited past GitHub's 24 hours in the queue while the machine was off, or
  none at all): `release.yml` is started again for this platform alone (`only: macos`), at most 3 times for a release,
  then the coordinator is told. The coordinator is never told of a release that is not newer than the installed version;
  `release.yml` is started again for it all the same. So a Mac back online gets its file checked, published and installed by itself.

### Setting a machine up (once, no root)

From a checkout: `sh scripts/install-updater.sh`. Anywhere `gh` is logged in:

```sh
gh api -H 'Accept: application/vnd.github.raw' repos/Nepiii/herdr-projects-continuity/contents/scripts/install-updater.sh | sh
```

It puts `install-release.sh` in the data folder's `bin/`, sets the timer, and runs it once at once: the release
waiting is installed. The script then keeps itself up to date; one from before it did (it has no `own_script`) needs
`install-updater.sh` run once more. `TELL_PROJECT=<project>` in front of it names
the project whose coordinator hears what goes wrong (a machine behind, a repo that cannot be read, a release without its file); the timer keeps it,
and a run again without `TELL_PROJECT` keeps the project the timer has (`TELL_PROJECT=` empty takes it away).

### By hand

```sh
sh scripts/install-release.sh                 # the newest release, for you
sh scripts/install-release.sh 1.2.46          # that one, if it is newer than yours
sh scripts/install-release.sh rollback 1.2.46 # the program kept before 1.2.46 goes back
```
