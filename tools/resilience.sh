#!/usr/bin/env bash
# Resilience tests in a nested niri (never the live session): the shell is started by the real restart loop of the live session
# (`nemo-shell niri start-line`), then
#   1. kill -9: the desktop is back in seconds, the settings are the same bytes, the exit status (137) is on record;
#   2. a crash loop: three kills in a row and the next start announces safe mode.
# Not part of the gate (it needs a Wayland session and about a minute); run it before a release: tools/resilience.sh
set -uo pipefail
ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
# shellcheck source=tools/nested-session.sh
source "$ROOT/tools/nested-session.sh"
ok() { printf '\e[32m✓ %s\e[0m\n' "$1"; }
bad() { printf '\e[31m✗ %s\e[0m\n' "$1"; fail=1; }
fail=0
nested_available || { echo "resilience: no Wayland session or no niri: skipped"; exit 0; }
BIN="$ROOT/shell/target/release/nemo-shell"
[[ -x $BIN ]] || { echo "resilience: build the release shell first"; exit 2; }
NESTED_SPAWN="$("$BIN" niri start-line)"; export NESTED_SPAWN
NESTED_SETTLE=6 nested_start minimal || { echo "resilience: the nested session did not start"; exit 1; }
trap nested_stop EXIT
home="$NESTED_DIR/home"
cfg="$home/.config/nemo/shell.json"
before="$(sha256sum "$cfg" | cut -d' ' -f1)"

wait_shell() { # echoes the pid of a shell newer than $1, within 6 s
  local i p
  for i in $(seq 1 120); do
    p="$(nested_find_shell)"
    [[ -n $p && $p != "$1" ]] && { echo "$p"; return 0; }
    sleep 0.05
  done
  return 1
}

# 1. kill -9
old="$(nested_find_shell)"
t0=$(date +%s.%N)
kill -9 "$old"
new="$(wait_shell "$old")" && t1=$(date +%s.%N) || new=""
if [[ -n $new ]]; then
  dt="$(awk -v a="$t0" -v b="$t1" 'BEGIN{printf "%.1f", b-a}')"
  awk -v d="$dt" 'BEGIN{exit !(d <= 3.0)}' && ok "kill -9: the shell is back in $dt s" || bad "kill -9: the shell took $dt s (limit 3 s)"
else
  bad "kill -9: the shell did not come back"
fi
after="$(sha256sum "$cfg" | cut -d' ' -f1)"
[[ $before == "$after" ]] && ok "the settings file is the same bytes" || bad "the settings file changed"
grep -q " 137$" "$home/.local/state/nemo/shell-exits.log" 2>/dev/null && ok "the exit status (137) is on record" || bad "no exit status recorded"

# 2. a crash loop: two more kills, then the next start must say safe mode
for n in 1 2; do
  sleep 1
  cur="$(nested_find_shell)"; [[ -n $cur ]] || { bad "no shell to kill"; break; }
  kill -9 "$cur"; wait_shell "$cur" >/dev/null || { bad "the shell did not come back after kill $((n + 1))"; break; }
done
sleep 3
if [[ -e "$home/.local/state/nemo/safe-mode" ]]; then ok "three crashes in a row: the next start is in safe mode"; else bad "no safe mode after three crashes (the marker is missing: $home/.local/state/nemo/safe-mode)"; fi
# no compositor (a logout leaves the socket file behind): a clean exit, so the start loop stops and nothing counts as a crash
d=$(mktemp -d); mkdir -p "$d/run" "$d/home"; chmod 700 "$d/run"
python3 -c "import socket;s=socket.socket(socket.AF_UNIX);s.bind('$d/run/wayland-9');s.close()"
env -i HOME="$d/home" XDG_RUNTIME_DIR="$d/run" WAYLAND_DISPLAY=wayland-9 PATH=/usr/bin:/bin timeout 20 "$BIN" >/dev/null 2>&1; rc=$?
[[ $rc == 0 ]] && ok "a dead compositor socket is a clean exit" || bad "a dead compositor socket gave exit $rc"
rm -rf "$d"
exit $fail
