#!/usr/bin/env bash
# The scheduled dependency audit, on this Mac with launchd and never as a schedule on GitHub. It
# exists only if the owner asks for it. A LaunchAgent runs `make audit` every day; a
# failure posts a macOS notification, and the output goes to ~/Library/Logs/huda-audit.log.
# A Mac asleep at that hour runs it when it wakes.
#
#   scripts/audit_schedule.sh install [HOUR]   # make audit-schedule (default hour: 9)
#   scripts/audit_schedule.sh uninstall        # make audit-unschedule
#   scripts/audit_schedule.sh status
#   scripts/audit_schedule.sh run              # what launchd starts
set -euo pipefail

LABEL=com.devsolux.huda.audit
PLIST="$HOME/Library/LaunchAgents/$LABEL.plist"
LOG="$HOME/Library/Logs/huda-audit.log"
ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd -P)"
DOMAIN="gui/$(id -u)"

fail() { echo "error: $*" >&2; exit 1; }
xml() { sed -e 's/&/\&amp;/g' -e 's/</\&lt;/g' -e 's/>/\&gt;/g' <<<"$1"; }

[ "$(uname -s)" = Darwin ] || fail "launchd is macOS only; schedule make audit with cron instead."

case "${1:-}" in
  install)
    hour="${2:-9}"
    [[ "$hour" =~ ^([0-9]|1[0-9]|2[0-3])$ ]] || fail "the hour is 0 to 23, not '$hour'."
    # launchd starts a job with a minimal PATH; the job keeps the one these tools are found on now.
    for tool in make cargo trivy gh; do
      command -v "$tool" >/dev/null 2>&1 || fail "$tool is not on PATH."
    done
    cargo audit --version >/dev/null 2>&1 || fail "cargo-audit is required (cargo install cargo-audit --locked)."
    mkdir -p "$(dirname "$PLIST")" "$(dirname "$LOG")"
    cat >"$PLIST" <<EOF
<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
<plist version="1.0">
<dict>
  <key>Label</key>
  <string>$LABEL</string>
  <key>ProgramArguments</key>
  <array>
    <string>/bin/bash</string>
    <string>$(xml "$ROOT/scripts/audit_schedule.sh")</string>
    <string>run</string>
  </array>
  <key>EnvironmentVariables</key>
  <dict>
    <key>PATH</key>
    <string>$(xml "$PATH")</string>
  </dict>
  <key>StartCalendarInterval</key>
  <dict>
    <key>Hour</key>
    <integer>$hour</integer>
    <key>Minute</key>
    <integer>0</integer>
  </dict>
  <key>StandardOutPath</key>
  <string>$(xml "$LOG")</string>
  <key>StandardErrorPath</key>
  <string>$(xml "$LOG")</string>
  <key>ProcessType</key>
  <string>Background</string>
</dict>
</plist>
EOF
    plutil -lint "$PLIST" >/dev/null
    launchctl bootout "$DOMAIN/$LABEL" 2>/dev/null || true
    launchctl bootstrap "$DOMAIN" "$PLIST"
    printf 'Scheduled make audit in %s every day at %02d:00.\nLog: %s\nRun it now: launchctl kickstart %s/%s\n' \
      "$ROOT" "$hour" "$LOG" "$DOMAIN" "$LABEL"
    ;;
  uninstall)
    launchctl bootout "$DOMAIN/$LABEL" 2>/dev/null || true
    if [ -f "$PLIST" ]; then
      rm -- "$PLIST"
      echo "Removed the scheduled make audit."
    else
      echo "No scheduled make audit was installed."
    fi
    ;;
  status)
    if launchctl print "$DOMAIN/$LABEL" >/dev/null 2>&1; then
      launchctl print "$DOMAIN/$LABEL" | grep -E '^\s*(state|last exit code|runs) ='
      echo "Log: $LOG"
    else
      echo "No scheduled make audit is loaded."
    fi
    ;;
  run)
    echo "=== $(date '+%Y-%m-%d %H:%M:%S') make audit in $ROOT"
    if make -C "$ROOT" --no-print-directory audit; then
      echo "=== passed"
    else
      echo "=== FAILED"
      osascript -e 'display notification "make audit found a problem. See ~/Library/Logs/huda-audit.log." with title "Huda audit"' || true
      exit 1
    fi
    ;;
  *)
    fail "usage: $0 install [HOUR] | uninstall | status | run"
    ;;
esac
