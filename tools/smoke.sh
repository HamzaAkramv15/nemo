#!/usr/bin/env bash
# Smoke test with no screen and no GPU: a headless sway (software renderer) is the compositor, a real neri-shell runs on it with a throwaway
# home and a private bus, and the shell is driven through its own IPC: every window it can open is opened and closed, the pages of settings
# are walked, and the shell must still answer at the end and never have logged a panic. It does not test niri (the shell works without it,
# with the niri-dependent parts idle); tools/e2e.sh does that on a desktop. For CI and containers: sway, dbus and the release shell.
#   tools/smoke.sh
set -uo pipefail
ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
BIN="${NERI_SHELL_BIN:-$ROOT/shell/target/release/neri-shell}"
for c in sway dbus-run-session; do command -v "$c" >/dev/null || { echo "smoke: $c is needed" >&2; exit 2; }; done
[[ -x $BIN ]] || { echo "smoke: build the release shell first (or set NERI_SHELL_BIN)" >&2; exit 2; }
T="$(mktemp -d)"; chmod 700 "$T"; mkdir -p "$T/run" "$T/home"; chmod 700 "$T/run"
export XDG_RUNTIME_DIR="$T/run" WLR_BACKENDS=headless WLR_RENDERER=pixman WLR_LIBINPUT_NO_DEVICES=1 XDG_SESSION_TYPE=wayland
echo 'output HEADLESS-1 resolution 1920x1080' >"$T/sway.conf"
sway -c "$T/sway.conf" >"$T/sway.log" 2>&1 & SWAY=$!
SHELLPID=""
trap '[[ -n $SHELLPID ]] && kill $SHELLPID 2>/dev/null; kill $SWAY 2>/dev/null; rm -rf "$T"' EXIT
for _ in $(seq 1 50); do s="$(ls "$T/run" 2>/dev/null | grep '^wayland-[0-9]*$' | head -1)"; [[ -n $s ]] && break; sleep 0.2; done
[[ -n ${s:-} ]] || { echo "smoke: sway did not start"; cat "$T/sway.log"; exit 1; }
export WAYLAND_DISPLAY="$s" HOME="$T/home" XDG_CONFIG_HOME="$T/home/.config" XDG_STATE_HOME="$T/home/.local/state" XDG_CACHE_HOME="$T/home/.cache" XDG_DATA_HOME="$T/home/.local/share"
export NERI_NO_KBD=1 LANG=C.UTF-8
fail=0
ok() { printf '  ok   %s\n' "$*"; }
bad() { printf '  FAIL %s\n' "$*"; fail=1; }
# the shell and every command run in one private bus session, so the notification name and the IPC socket are ours
cat >"$T/driver.sh" <<'DRV'
BIN="$1"; T="$2"
  "$BIN" >"$T/shell.log" 2>&1 & P=$!
  echo $P >"$T/shell.pid"
  for _ in $(seq 1 60); do "$BIN" msg ping >/dev/null 2>&1 && break; sleep 0.5; done
  "$BIN" msg ping >/dev/null 2>&1 || { echo "NOPING"; exit 3; }
  tabs="$("$BIN" shot --help 2>&1 | grep -o "settings:[a-z]*" | cut -d: -f2 | sort -u | sed "s/^/settings /")"
  [ -n "$tabs" ] || { echo "NO-TABS"; exit 6; }
  IFS=$'\n'; set -f
  for step in launcher launcher cheat cheat gallery gallery power power settings $tabs settings clipboard clipboard walls walls; do
    set +f; IFS=" "; "$BIN" msg $step >/dev/null 2>&1 || { case "$step" in "settings "*) echo "skipped (not a settings page): $step"; continue ;; *) echo "REFUSED $step" ;; esac; }
    sleep 0.4; set -f; IFS=$'\n'
    kill -0 $P 2>/dev/null || { echo "DIED after: $step"; exit 4; }
    "$BIN" msg ping >/dev/null 2>&1 || { echo "HUNG after: $step"; exit 5; }
  done
  echo "STEPS-OK"
  "$BIN" msg quit >/dev/null 2>&1; wait $P 2>/dev/null; echo "EXIT=$?"
DRV
dbus-run-session -- bash "$T/driver.sh" "$BIN" "$T" >"$T/driver.out" 2>&1
rc=$?
cat "$T/driver.out" | sed 's/^/  /'
grep -q "STEPS-OK" "$T/driver.out" && ok "every window opened and closed, the shell kept answering" || bad "the walk through the windows failed (driver exit $rc)"
grep -q "REFUSED" "$T/driver.out" && bad "a command was refused" || ok "every command was accepted"
if grep -qiE "panicked|thread '.*' panicked|SIGSEGV|stack overflow" "$T/shell.log"; then bad "the shell log has a panic"; grep -iE "panicked" -A3 "$T/shell.log" | head -8; else ok "no panic in the shell log"; fi
grep -q "EXIT=0" "$T/driver.out" && ok "clean exit on quit" || bad "the shell did not exit cleanly on quit"
((fail)) && { echo "--- shell.log"; tail -25 "$T/shell.log"; echo "--- sway.log"; tail -8 "$T/sway.log"; }
exit $fail
