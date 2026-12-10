#!/bin/sh
# One whole suite at a time on a Mac, whoever starts it: this repo's checks and another repo's whose suite takes the
# same lock. Sourced by scripts/check.sh and scripts/run-tests.sh; `sl_run <command>` runs the command under the lock and
# exits with its code, or returns at once where there is no lock to take. docs/testing.md.
#
# The lock is the kernel's, on a file that stays: it goes when the process that holds it does, however that ends. This
# shell holds it, open as its 9, until the command ends, and the command gets no 9: nothing the suite leaves behind can
# keep the lock.
sl_file=/private/tmp/suite-complete-mac.lock
sl_run() {
  # A suite that a suite started is already in its turn, taken at its word; CI has an account, and a turn, of its own; only macOS has lockf.
  [ "$SUITE_COMPLETE_TENUE" != 1 ] && [ -z "$CI" ] && command -v lockf >/dev/null 2>&1 || return 0
  # Opened to read, so a file another account or a sandbox keeps from being written still locks. Tried in a subshell: a
  # failed `exec` ends the shell.
  ( [ -e "$sl_file" ] || : >> "$sl_file" ) 2>/dev/null || true
  if ! ( exec 9< "$sl_file" ) 2>/dev/null; then
    echo "The lock of the whole suite ($sl_file) cannot be opened: this suite runs without it." >&2
    return 0
  fi
  exec 9< "$sl_file"
  sl_rc=0; lockf -s -t 0 9 || sl_rc=$?
  if [ "$sl_rc" = 75 ]; then # another holds it
    echo "Another whole suite runs on this Mac: this one waits its turn ($sl_file)." >&2
    [ -z "$HERDR_PROJECTS_PROGRESS" ] || printf '%s\n' '{"state":"waiting"}' > "$HERDR_PROJECTS_PROGRESS" || true
    sl_rc=0; lockf -s 9 || sl_rc=$?
    [ "$sl_rc" != 0 ] || echo "Its turn came: the whole suite starts now." >&2
  fi
  if [ "$sl_rc" != 0 ]; then
    exec 9<&-
    echo "The lock of the whole suite ($sl_file) cannot be taken (lockf: $sl_rc): this suite runs without it." >&2
    return 0
  fi
  trap - EXIT # what the command says of its end is all there is to say
  sl_rc=0; SUITE_COMPLETE_TENUE=1 "$@" 9<&- || sl_rc=$?
  exit "$sl_rc"
}
