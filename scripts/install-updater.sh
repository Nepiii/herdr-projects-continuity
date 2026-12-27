#!/bin/sh
# Sets up the timer that keeps this machine's board on the newest release, as the board's user, with no root.
#
#   sh scripts/install-updater.sh          (from a checkout)
#   gh api -H 'Accept: application/vnd.github.raw' repos/Nepiii/herdr-projects-continuity/contents/scripts/install-updater.sh | sh
#
# It puts install-release.sh in the board's data folder (bin/install-release.sh: taken from beside this file, or from
# main on GitHub with `gh` when this one was piped), then a timer that runs it every 15 minutes and 2 minutes after
# the machine starts (on Linux, a quarter hour missed while it slept is run at once on waking): a user systemd timer on
# Linux (herdr-projects-update.timer, with linger the timer runs with no one logged in), a LaunchAgent on macOS
# (herdr-projects.update, while its user is logged in; it touches no other LaunchAgent: one an older install made under
# another label is taken out by hand, docs/releases.md). Its output goes to the data folder's install-release.log.
# Then it runs it once, now: the release waiting is installed. From then on install-release.sh keeps itself on the version
# of the board installed (its own comment says how): this one is run again only to change REPO or TELL_PROJECT, or on a
# machine whose install-release.sh is from before it did.
set -eu
REPO=${REPO:-Nepiii/herdr-projects-continuity}
# The project whose coordinator install-release.sh tells what goes wrong, kept in the timer. A run given TELL_PROJECT
# (empty too) writes it; a run not given it keeps the one the timer has (none at the first run).
units=${XDG_CONFIG_HOME:-$HOME/.config}/systemd/user
plist=$HOME/Library/LaunchAgents/herdr-projects.update.plist
if [ -z "${TELL_PROJECT+given}" ]; then
  case "$(uname -s)" in
    Linux) TELL_PROJECT=$(sed -n 's/^Environment=TELL_PROJECT=//p' "$units/herdr-projects-update.service" 2>/dev/null | head -n 1) ;;
    Darwin) TELL_PROJECT=$(sed -n 's/.*<key>TELL_PROJECT<\/key><string>\([^<]*\)<\/string>.*/\1/p' "$plist" 2>/dev/null | head -n 1) ;;
  esac
fi
TELL_PROJECT=${TELL_PROJECT:-}
data=${HERDR_PROJECTS_HOME:-$HOME/.herdr-projects}/data
script=$data/bin/install-release.sh
log=$data/install-release.log
path="/opt/homebrew/bin:/usr/local/bin:$HOME/.local/bin:/usr/bin:/bin:/usr/sbin:/sbin"
mkdir -p "$data/bin"

here=$(dirname "$0")
if [ -f "$here/install-release.sh" ]; then cp "$here/install-release.sh" "$script.new"
else gh api -H 'Accept: application/vnd.github.raw' "repos/$REPO/contents/scripts/install-release.sh" > "$script.new"; fi
sh -n "$script.new" && mv -f "$script.new" "$script"

case "$(uname -s)" in
  Linux)
    mkdir -p "$units"
    cat > "$units/herdr-projects-update.service" <<EOF
[Unit]
Description=Install the newest herdr-projects release (scripts/install-release.sh)

[Service]
Type=oneshot
Environment=PATH=$path
Environment=REPO=$REPO
Environment=TELL_PROJECT=$TELL_PROJECT
ExecStart=/bin/sh $script latest
StandardOutput=append:$log
StandardError=append:$log
EOF
    cat > "$units/herdr-projects-update.timer" <<EOF
[Unit]
Description=Install the newest herdr-projects release, every 15 minutes

[Timer]
OnBootSec=2min
OnCalendar=*:0/15
Persistent=true

[Install]
WantedBy=timers.target
EOF
    systemctl --user daemon-reload
    systemctl --user enable --now herdr-projects-update.timer
    systemctl --user start herdr-projects-update.service || true
    ;;
  Darwin)
    label=herdr-projects.update
    mkdir -p "$HOME/Library/LaunchAgents"
    cat > "$plist" <<EOF
<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
<plist version="1.0">
<dict>
  <key>Label</key><string>$label</string>
  <key>ProgramArguments</key><array><string>/bin/sh</string><string>$script</string><string>latest</string></array>
  <key>EnvironmentVariables</key><dict><key>PATH</key><string>$path</string><key>REPO</key><string>$REPO</string><key>TELL_PROJECT</key><string>$TELL_PROJECT</string></dict>
  <key>RunAtLoad</key><true/>
  <key>StartInterval</key><integer>900</integer>
  <key>StandardOutPath</key><string>$log</string>
  <key>StandardErrorPath</key><string>$log</string>
</dict>
</plist>
EOF
    # Only its own LaunchAgent, by its exact label: no other is ever unloaded or removed, whatever it runs or watches.
    launchctl bootout "gui/$(id -u)/$label" 2>/dev/null || true
    launchctl bootstrap "gui/$(id -u)" "$plist"
    ;;
  *) echo "no timer for $(uname -s)"; exit 1 ;;
esac
echo "timer set: $script every 15 minutes, output in $log"
[ "$(uname -s)" = Linux ] || sleep 5
tail -n 5 "$log" 2>/dev/null || true
