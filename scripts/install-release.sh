#!/bin/sh
# Installs a release of the board for the user who runs it, and puts the old program back when the new one fails.
#
#   sh scripts/install-release.sh [<version>|latest]   (latest by default: the newest release holding this machine's file)
#   sh scripts/install-release.sh rollback <version>    (puts back the program kept before <version> was installed)
#
# The program is the one the launcher (~/.herdr-projects/data/bin/herdr-projects, or $LAUNCHER) runs, as
# `herdr-projects version` names it. A version not newer than the one there: nothing is done, so a run again, or a
# late run for an older release, changes nothing and never goes back. Otherwise: the release's file for this program
# and its .sha256 are downloaded with `gh` from $REPO (Nepiii/herdr-projects-continuity by default), the checksum checked, a copy
# of the program kept as `<program>.avant-v<version>` (never written again once there, so a run again keeps the true
# old one), `herdr-projects update <version>` run from that download, then `herdr-projects version` must say that
# version and `herdr-projects list --json` must work (the board reads its own data). When either fails, the kept copy
# is put back (its version written in `<program>.version`, read by bin/run.sh) and the run fails. Each outcome is a
# line in keeper.log, in the board's data folder, and an event in its measures.jsonl (`herdr-projects install-note`:
# installed, install-failed). After each run, when the program is still 2 releases or more behind the newest, the
# coordinator of the project $TELL_PROJECT names is told once for that newest release (`coordinator --project
# <project> tell`); with TELL_PROJECT unset, nobody is told and keeper.log says so, once, and nothing counts as told:
# the first run with a project names tells it.
# A release is published one platform at a time (release.yml): for each of the 30 newest releases without a file for this machine
# (not only the newest: every version gets its check), its run still going changes nothing; a job of this machine's platform that failed in it (the macOS check, a
# build; not the build of the other macOS file, which is published on its own) is a
# line in keeper.log and the coordinator told, once for that release; no run left waiting and none failed (one that
# waited past GitHub's 24 hours in the queue while the machine was off) starts release.yml again for this platform
# alone, at most 3 times for a release, and then the coordinator is told.
# A repo whose newest release can no longer be read (archived, renamed, gone: at once; no answer: after 12 runs in a
# row) is never "nothing to do": the run fails, and the coordinator is told once, until it is read again.
# A release put in place and taken out again is written in install-taken-out and not tried again as the newest (a
# download or a checksum that failed is tried again at the next run). Each try is also a job on
# GitHub, install-report.yml, started with the board user's gh: it fails when the install failed.
# The copy the timer runs (bin/install-release.sh in the data folder) keeps itself up to date: each run (but a rollback)
# ends by comparing it with this same file at the tag of the version that runs, so an update brings its script and an older copy on a board
# up to date is caught up. A new one is put in place by a rename, after `sh -n`: the run going on keeps the old file. One
# that cannot be fetched or is not valid changes nothing, is a line in keeper.log, and is tried again at the next run. A
# tag from before this (no own_script in its file) is never taken: it could not replace itself again. The timer and its
# settings are not touched.
# Run by the machine's own timer (scripts/install-updater.sh), as the board's user: no root.
set -eu

REPO=${REPO:-Nepiii/herdr-projects-continuity}
# The project whose coordinator hears what goes wrong with the releases of this machine: none by default.
TELL_PROJECT=${TELL_PROJECT:-}
lost="" # why the newest release of $REPO can no longer be read: empty while it can
data=${HERDR_PROJECTS_HOME:-$HOME/.herdr-projects}/data
launcher=${LAUNCHER:-$data/bin/herdr-projects}

journal() { mkdir -p "$data" && printf '%s install %s\n' "$(date -u +%Y-%m-%dT%H:%M:%SZ)" "$*" >> "$data/keeper.log"; }
# The event in measures.jsonl, through the program (an older one without install-note: keeper.log only).
note() { "$launcher" install-note "$@" >/dev/null 2>&1 || true; }
# A job on GitHub for each outcome of a try (install-report.yml, run with the board user's gh): a failure fails it. The
# repo is public: it gets the version and the outcome only, never this machine's name nor what failed (keeper.log has it).
report() {
  gh workflow run install-report.yml -R "$REPO" -f version="$v" -f outcome="$1" >/dev/null 2>&1 \
    || journal "could not start install-report.yml on GitHub for $v ($1)"
}
fail() {
  echo "::error::$*"; journal "failed: $*"
  if [ -n "${tried:-}" ]; then
    note failed "$v" "$current" "$*"; report failed
  fi
  # only a release put in place and taken out again: a download or checksum that failed is tried at the next run
  if [ -n "${taken_out:-}" ]; then printf '%s\n' "$v" > "$data/install-taken-out"; fi
  afterwards; exit 1
}
afterwards() { own_script; behind; if [ -n "$lost" ]; then lost_repo; else missing; fi; }
# Puts the install-release.sh of the version that runs in place of the timer's copy (see the comment at the top). Never
# fails the run; with no copy there (no timer set up), nothing. The line `own_script() {` never changes: the copies
# already installed look for it in every later version, and one without it would no longer be taken.
own_script() {
  mine=$data/bin/install-release.sh next=$data/bin/install-release.sh.new.$$
  if [ ! -f "$mine" ] || [ -z "${now:-}" ]; then return 0; fi
  if ! gh api "repos/$REPO/contents/scripts/install-release.sh?ref=v$now" -H 'Accept: application/vnd.github.raw' > "$next" 2>/dev/null; then
    journal "cannot fetch install-release.sh of v$now from $REPO: the one there stays"
  elif [ "$(head -n 1 "$next")" != '#!/bin/sh' ] || ! /bin/sh -n "$next" 2>/dev/null; then
    journal "install-release.sh of v$now is not a valid script: the one there stays"
  elif ! grep -q '^own_script() {' "$next"; then echo "install-release.sh of v$now cannot replace itself: the one there stays"
  elif cmp -s "$next" "$mine"; then :
  elif mv -f "$next" "$mine"; then journal "install-release.sh is now the one of v$now"
  else journal "cannot put install-release.sh of v$now in place: the one there stays"; fi
  rm -f "$next"
}
# Whether $1 was already written in keeper.log as told to nobody (TELL_PROJECT unset), in install-untold.
untold() { [ -z "$TELL_PROJECT" ] && grep -qxF "$1" "$data/install-untold" 2>/dev/null; }
# Tells $TELL_PROJECT's coordinator $1, with a line in keeper.log; fails when it is not told. With no project named,
# keeper.log alone says it, once (install-untold), and it is not told: a project named later is told it.
tell() {
  if [ -z "$TELL_PROJECT" ]; then untold "$1" || { journal "no coordinator told (TELL_PROJECT is not set): $1"; printf '%s\n' "$1" >> "$data/install-untold"; }; return 1; fi
  if "$launcher" coordinator --project "$TELL_PROJECT" tell "$1" >/dev/null 2>&1; then journal "told the $TELL_PROJECT coordinator: $1"
  else journal "could not tell the $TELL_PROJECT coordinator: $1"; return 1; fi
}
# Tells the coordinator, once for each newest release, when this machine is 2 releases or more behind it.
behind() {
  [ -n "${current:-}" ] || return 0
  tags=$(with_file) || return 0
  n=0 newest=""
  for t in $tags; do t=${t#v}; if newer "$t" "$now"; then n=$((n + 1)); if [ -z "$newest" ] || newer "$t" "$newest"; then newest=$t; fi; fi; done
  [ "$n" -ge 2 ] || return 0
  [ "$(cat "$data/install-behind" 2>/dev/null)" != "$newest" ] || return 0
  msg="Outillage : le board de $(hostname) est en $now, $n releases de retard sur $newest ; voir keeper.log (lignes install)"
  untold "$msg" && return 0
  if tell "$msg"; then printf '%s\n' "$newest" > "$data/install-behind"; fi
}
# Sets $lost when $REPO is archived, renamed or gone (GitHub still serves an archived repo's old releases, and a renamed
# one's under its old name); fails when GitHub does not say.
look_at_repo() {
  if said=$(gh api "repos/$REPO" -q '"\(.archived) \(.full_name)"' 2>&1); then
    said=$(printf '%s\n' "$said" | grep -E '^(true|false) ' | head -n 1) # not a notice gh prints beside it
    [ -n "$said" ] || return 1
    name=${said#* }
    case "$said" in
      true\ *) lost="dépôt archivé" ;;
      *) [ "$(printf '%s' "$name" | tr A-Z a-z)" = "$(printf '%s' "$REPO" | tr A-Z a-z)" ] || lost="dépôt renommé en $name" ;;
    esac
  else case "$said" in *"HTTP 404"*) lost="dépôt introuvable" ;; *) return 1 ;; esac; fi
}
# The newest release could not be read, the repo not known to be lost: lost after 12 runs in a row (3 hours awake).
unread() {
  [ -z "$lost" ] || return 0
  times=$(cat "$data/install-unread" 2>/dev/null || true); times=$((${times:-0} + 1))
  printf '%s\n' "$times" > "$data/install-unread"
  [ "$times" -lt 12 ] || lost="illisible 12 fois de suite"
}
# Tells the coordinator, once for $REPO and why (install-lost, taken away once the repo is in order again).
lost_repo() {
  [ "$(cat "$data/install-lost" 2>/dev/null)" != "$REPO $lost" ] || return 0
  msg="Outillage : le board de $(hostname) est en $now et ne sait plus lire la dernière release de $REPO ($lost) ; relancer scripts/install-updater.sh avec le bon dépôt"
  untold "$msg" && return 0
  if tell "$msg"; then printf '%s\n' "$REPO $lost" > "$data/install-lost"; fi
}
# The published releases that hold this machine's file, one tag a line.
with_file() {
  gh api "repos/$REPO/releases?per_page=30" -q ".[] | select(.draft or .prerelease | not) | select(any(.assets[]; .name == \"$asset\")) | .tag_name" 2>/dev/null
}
# The newest of the versions given (with a `v` before them or not), without its `v`.
newest_of() { n=""; for t in "$@"; do t=${t#v}; if [ -z "$n" ] || newer "$t" "$n"; then n=$t; fi; done; printf '%s\n' "$n"; }
# Tells the coordinator, with a line in keeper.log, once for the release $1, that it has no file for this machine: $2
# says why. Nothing is said of a release this machine already has, or is past.
no_file() {
  newer "${1#v}" "$now" || return 0
  ! grep -qx "$1" "$data/install-missing" 2>/dev/null || return 0
  msg="Outillage : la release $1 n'a pas de fichier $os, $(hostname) reste en $now ; $2 (les fusions continuent)"
  untold "$msg" && return 0
  journal "$1 has no $os file: $2"
  if tell "$msg"; then printf '%s\n' "$1" >> "$data/install-missing"; fi
}
# Each published release without this machine's file, not only the newest: every version gets its check (see the
# comment at the top).
missing() {
  [ -n "${asset:-}" ] || return 0
  late=$(gh api "repos/$REPO/releases?per_page=30" -q ".[] | select(.draft or .prerelease | not) | select(any(.assets[]; .name == \"$asset\") | not) | .tag_name" 2>/dev/null) || return 0
  [ -n "$late" ] || return 0
  runs=$(gh run list -R "$REPO" -w release.yml -L 100 --json databaseId,status,url,displayTitle \
    -q '.[] | "\(.databaseId) \(.status) \(.url) \(.displayTitle)"' 2>/dev/null) || return 0
  for top in $late; do late_one "$top"; done
}
# Release $1, without this machine's file: waited for, told, or started again. Reads $runs.
late_one() {
  top=$1 last="" last_url=""
  while read -r id st url title; do
    case "$title" in "Release $top"|"Release $top ("*) ;; *) continue ;; esac
    if [ "$st" != completed ]; then echo "$top has no $os file yet, its release still runs: $url"; return 0; fi
    [ -n "$last" ] || { last=$id; last_url=$url; }
  done <<RUNS
$runs
RUNS
  if [ -n "$last" ]; then
    failed=$(gh run view "$last" -R "$REPO" --json jobs \
      -q ".jobs[] | select((.conclusion == \"failure\" or .conclusion == \"timed_out\") and (.steps | length) > 0 and (.name | startswith(\"$os \")) and ((.name | endswith(\"-apple-darwin\") | not) or (.name | startswith(\"macos $arch-\")))) | .name" 2>/dev/null \
      | tr '\n' ',' | sed 's/,$//; s/,/, /g')
    if [ -n "$failed" ]; then no_file "$top" "son run de release a échoué ($failed) : $last_url"; return 0; fi
  fi
  tries=$(grep -cx "$top" "$data/install-restarted" 2>/dev/null || true)
  if [ "${tries:-0}" -ge 3 ]; then no_file "$top" "release.yml relancé 3 fois pour $os, toujours sans fichier : ${last_url:-aucun run}"; return 0; fi
  if gh workflow run release.yml -R "$REPO" --ref main -f tag="$top" -f only="$os" >/dev/null 2>&1; then
    printf '%s\n' "$top" >> "$data/install-restarted"
    journal "started release.yml again for $top, $os only (before: ${last_url:-no run of it})"
  else journal "could not start release.yml again for $top, $os only"; fi
}
said_version() { sed -n 's/^herdr-projects \([^ ]*\) .*/\1/p'; }
# true when version $1 is newer than $2 (numbers compared one by one)
newer() { [ "$1" != "$2" ] && [ "$(printf '%s\n%s\n' "$1" "$2" | sort -t. -k1,1n -k2,2n -k3,3n -k4,4n | tail -n 1)" = "$1" ]; }
sum_ok() { if command -v sha256sum >/dev/null 2>&1; then sha256sum -c "$1"; else shasum -a 256 -c "$1"; fi; }
# Puts the copy $1 in place of the program, and its version in <program>.version when that file is there.
put_back() {
  cp -p "$1" "$exe.back.$$" && mv -f "$exe.back.$$" "$exe"
  old=$("$exe" version 2>/dev/null | said_version)
  if [ -e "$exe.version" ] && [ -n "$old" ]; then printf '%s\n' "$old" > "$exe.version"; fi
}

[ -x "$launcher" ] || fail "no board installed for $(id -un): $launcher is missing"
before=$("$launcher" version) || fail "the board's program does not answer: $launcher version"
echo "before: $before"
exe=$(printf '%s\n' "$before" | sed -n 's/^herdr-projects [^ ]* (\(.*\))$/\1/p')
[ -f "$exe" ] || fail "cannot tell which program runs from: $before"
asset=$(basename "$exe") # herdr-projects-<os>-<arch>: the release's file for this program
os=${asset#herdr-projects-}; os=${os%%-*}; arch=${asset##*-}
current=$(printf '%s\n' "$before" | said_version)
now=$current

if [ "${1:-}" = rollback ]; then
  v=${2:?the version whose kept copy to put back}; v=${v#v}
  [ -f "$exe.avant-v$v" ] || fail "no copy kept before $v: $exe.avant-v$v"
  put_back "$exe.avant-v$v"
  after=$("$launcher" version); echo "after: $after"
  journal "put back the program kept before $v: $(printf '%s\n' "$after" | said_version)"
  exit 0
fi

want=${1:-latest}
if [ "$want" = latest ]; then
  known=1; look_at_repo || known=""
  want=$(newest_of $(with_file))
  [ -n "$want" ] || { unread; fail "cannot read the newest release of $REPO that holds $asset"; }
  rm -f "$data/install-unread"
  if [ -n "$known" ] && [ -z "$lost" ]; then rm -f "$data/install-lost"; fi
fi
v=${want#v}
case "$v" in ''|*[!0-9.]*|.*|*.|*..*) fail "not a version: $want" ;; esac
if [ -n "$lost" ] && ! newer "$v" "$current"; then
  echo "::error::cannot tell whether $current is the newest: $REPO ($lost)"; afterwards; exit 1
fi
if ! newer "$v" "$current"; then echo "$current is there, not older than $v: nothing to do"; afterwards; exit 0; fi
# A release that failed here is not tried again as the newest (every run would put it in and take it out): only when
# asked for by its number, or once a newer release is out.
if [ "${1:-latest}" = latest ] && [ "$(cat "$data/install-taken-out" 2>/dev/null)" = "$v" ]; then
  echo "$v was taken out already, it failed here: waiting for a newer release (or: install-release.sh $v)"; afterwards; exit 0
fi
tried=1

dir=$(mktemp -d "${TMPDIR:-/tmp}/install-release.XXXXXX")
trap 'rm -rf "$dir"' EXIT
mkdir -p "$dir/download/v$v"
gh release download "v$v" -R "$REPO" -p "$asset" -p "$asset.sha256" -D "$dir/download/v$v" \
  || fail "cannot download $asset of v$v from $REPO"
(cd "$dir/download/v$v" && sum_ok "$asset.sha256") || fail "the checksum of $asset in v$v does not match"
kept="$exe.avant-v$v"
if [ -e "$kept" ]; then echo "kept already: $kept"; else cp -p "$exe" "$kept"; fi

problem=""
HERDR_PROJECTS_RELEASES="file://$dir" "$launcher" update "$v" || problem="herdr-projects update $v failed"
if [ -z "$problem" ]; then
  after=$("$launcher" version 2>&1) || true
  echo "after: $after"
  case "$after" in "herdr-projects $v "*) ;; *) problem="expected herdr-projects $v, it says: $after" ;; esac
fi
if [ -z "$problem" ]; then "$launcher" list --json >/dev/null || problem="the board does not start: herdr-projects list failed"; fi
if [ -n "$problem" ]; then
  put_back "$kept"
  taken_out=1
  now=$("$launcher" version 2>/dev/null | said_version)
  fail "$problem; put back $now"
fi
now=$v
journal "installed $v (was $current)"
note installed "$v" "$current"
report installed
echo "installed $v"
afterwards
