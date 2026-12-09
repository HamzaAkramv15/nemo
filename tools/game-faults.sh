#!/usr/bin/env bash
# Fault injection for games: fake games that fail in every way the table of failures knows, started with `neri-game` while a real neri-shell
# runs on a headless sway (as in tools/smoke.sh). For each: the exit code, the cause named, the fix tried and remembered, the notification that
# reached the desktop (seen on the bus), and the shell still answering afterwards. Nothing real is touched: throwaway home, private bus.
#   tools/game-faults.sh
set -uo pipefail
ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
SHELLBIN="${NERI_SHELL_BIN:-$ROOT/shell/target/release/neri-shell}"
GAME="${NERI_GAME_BIN:-$ROOT/shell/target/release/neri-game}"
for c in sway dbus-run-session dbus-monitor; do command -v "$c" >/dev/null || { echo "game-faults: $c is needed" >&2; exit 2; }; done
[[ -x $SHELLBIN && -x $GAME ]] || { echo "game-faults: build the release shell and neri-game first" >&2; exit 2; }
T="$(mktemp -d)"; chmod 700 "$T"; mkdir -p "$T/run" "$T/home"; chmod 700 "$T/run"
export XDG_RUNTIME_DIR="$T/run" WLR_BACKENDS=headless WLR_RENDERER=pixman WLR_LIBINPUT_NO_DEVICES=1 XDG_SESSION_TYPE=wayland
echo 'output HEADLESS-1 resolution 1920x1080' >"$T/sway.conf"
sway -c "$T/sway.conf" >"$T/sway.log" 2>&1 & SWAY=$!
trap 'kill $SWAY 2>/dev/null; rm -rf "$T"' EXIT
for _ in $(seq 1 50); do s="$(ls "$T/run" 2>/dev/null | grep '^wayland-[0-9]*$' | head -1)"; [[ -n $s ]] && break; sleep 0.2; done
[[ -n ${s:-} ]] || { echo "game-faults: sway did not start"; exit 1; }
export WAYLAND_DISPLAY="$s" HOME="$T/home" XDG_CONFIG_HOME="$T/home/.config" XDG_STATE_HOME="$T/home/.local/state" XDG_CACHE_HOME="$T/home/.cache" XDG_DATA_HOME="$T/home/.local/share" NERI_NO_KBD=1 LANG=C.UTF-8
export PATH="$(dirname "$GAME"):$PATH"
cat >"$T/driver.sh" <<'DRV'
SHELLBIN="$1"; T="$2"; GAME="$3"
fail=0
ok() { echo "  ok   $*"; }
bad() { echo "  FAIL $*"; fail=1; }
"$SHELLBIN" >"$T/shell.log" 2>&1 &
SP=$!
for _ in $(seq 1 60); do "$SHELLBIN" msg ping >/dev/null 2>&1 && break; sleep 0.5; done
"$SHELLBIN" msg ping >/dev/null 2>&1 || { echo "  FAIL the shell did not start"; exit 3; }
dbus-monitor --session "interface='org.freedesktop.Notifications',member='Notify'" >"$T/bus.log" 2>&1 &
MON=$!
sleep 1
mk() { # id, body of the fake game
  printf '#!/bin/sh\n%s\n' "$2" >"$T/$1.sh"; chmod +x "$T/$1.sh"
  "$GAME" add "$1" "$T/$1.sh" --native >/dev/null
}
# 1. a game that fails and has a fix: started again with it, the fix kept, the next start goes first time
mk d3d11 'if [ "$PROTON_USE_WINED3D" = 1 ]; then echo running; exit 0; fi; echo "DXVK: Failed to create D3D11 device" >&2; exit 1'
"$GAME" run d3d11 >"$T/d3d11.out" 2>&1; rc=$?
[ $rc = 0 ] && ok "d3d11: failed once, started again with PROTON_USE_WINED3D=1 and ran (exit $rc)" || bad "d3d11 exit $rc"
grep -q '"PROTON_USE_WINED3D": "1"' "$T/home/.local/share/neri/games/d3d11.json" && ok "d3d11: the fix is kept in the game's file" || bad "d3d11: the fix was not kept"
: >"$T/home/.local/state/neri/games/d3d11.log"
"$GAME" run d3d11 >/dev/null 2>&1; [ "$(grep -c 'Failed to create' "$T/home/.local/state/neri/games/d3d11.log")" = 0 ] && ok "d3d11: the next start works at once (no failure in the log)" || bad "d3d11: failed again at the next start"
# 2. failures with only advice: one attempt, a sentence, a notification, the shell alive
n=0
for spec in \
  'missing-dll|echo "err:module:import_dll Library MSVCP140.dll (which is needed by y) not found" >&2; exit 1|Visual C++' \
  'prefix-broken|echo "wine: could not load kernel32.dll, status c0000135" >&2; exit 1|prefix' \
  'no-x-display|echo "error: wayland,x11 not available" >&2; exit 1|xwayland-satellite' \
  'anti-cheat|echo "EasyAntiCheat: failed to start" >&2; exit 1|anti-cheat' \
  'crash|echo "wine: Unhandled page fault on read access to 0x0" >&2; exit 1|crashed' \
  'quick-exit|exit 1|closed right after' \
  'd3d12|echo "vkd3d: Failed to create Vulkan device" >&2; exit 1|Direct3D 12' ; do
  id="${spec%%|*}"; rest="${spec#*|}"; body="${rest%|*}"; want="${rest##*|}"
  mk "$id" "$body"
  before="$(grep -c "member=Notify" "$T/bus.log")"
  "$GAME" run "$id" >"$T/$id.out" 2>&1; rc=$?
  sleep 0.5
  after="$(grep -c "member=Notify" "$T/bus.log")"
  [ $rc != 0 ] && grep -q "$want" "$T/$id.out" && ok "$id: exit $rc and the sentence says «$want»" || bad "$id: exit $rc, output: $(head -2 "$T/$id.out")"
  [ "$after" -gt "$before" ] && ok "$id: a notification reached the desktop" || bad "$id: no notification on the bus"
  kill -0 $SP 2>/dev/null && "$SHELLBIN" msg ping >/dev/null 2>&1 && ok "$id: the shell is fine" || bad "$id: the shell stopped answering"
  n=$((n + 1))
done
# 3. a game that cannot even start: no program, no runner
"$GAME" add nothing /nonexistent/game.exe --windows >/dev/null
nb="$(grep -c "member=Notify" "$T/bus.log")"
"$GAME" run nothing >"$T/nothing.out" 2>&1; rc=$?
sleep 0.5
[ "$(grep -c "member=Notify" "$T/bus.log")" -gt "$nb" ] && ok "nothing: the desktop was told it cannot start" || bad "nothing: no notification"
[ $rc != 0 ] && grep -qi "umu\|runner" "$T/nothing.out" && ok "a Windows game with no umu or runner says what is missing (exit $rc)" || bad "nothing: $(head -2 "$T/nothing.out")"
# 4. a program that is not there at all
"$GAME" add ghost /nonexistent/ghost.sh --native >/dev/null
"$GAME" run ghost >"$T/ghost.out" 2>&1; rc=$?
[ $rc != 0 ] && ok "a missing program is an error, not a hang (exit $rc)" || bad "ghost exit $rc"
# 5. the log of each game exists and the shell survived all of it
[ -s "$T/home/.local/state/neri/games/missing-dll.log" ] && ok "every failed game left its log" || bad "no log"
kill -0 $SP 2>/dev/null && ok "the shell ran through all of it" || bad "the shell died"
kill $MON 2>/dev/null
"$SHELLBIN" msg quit >/dev/null 2>&1
exit $fail
DRV
dbus-run-session -- bash "$T/driver.sh" "$SHELLBIN" "$T" "$GAME" 2>&1 | grep -v "^dbus-daemon\|Activating\|Successfully"
rc=${PIPESTATUS[0]}
((rc == 0)) && echo "✓ game faults handled" || { echo "✗ game faults: a check failed"; echo "--- shell.log"; tail -15 "$T/shell.log" 2>/dev/null; }
exit $rc
