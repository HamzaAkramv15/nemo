#!/usr/bin/env bash
# Soak test: a fixture shell in a nested niri gets synthetic events for a long time (panels opened and closed, settings tabs, the launcher),
# and its memory, threads and open files are sampled. A shell that leaks shows it as growth. Not part of the gate (it takes time and needs a
# Wayland session): a nightly or before a release.
#   tools/soak.sh [minutes]      default 3 (the check run by hand); 1440 is a day
# Limits for the growth between the first and the last sample: PSS +25 %, threads +2, open files +10.
set -uo pipefail
ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
# shellcheck source=tools/nested-session.sh
source "$ROOT/tools/nested-session.sh"
mins="${1:-3}"
[[ $mins =~ ^[0-9]+$ ]] || { echo "usage: tools/soak.sh [minutes]" >&2; exit 2; }
nested_available || { echo "soak: no Wayland session or no niri: skipped"; exit 0; }
[[ -x $ROOT/shell/target/release/neri-shell ]] || { echo "soak: build the release shell first"; exit 2; }
NESTED_SETTLE=20 nested_start realistic || { echo "soak: the nested session did not start"; exit 1; }
trap nested_stop EXIT
BIN="$ROOT/shell/target/release/neri-shell"
msg() { env -i HOME="$NESTED_DIR/home" XDG_CONFIG_HOME="$NESTED_DIR/home/.config" XDG_STATE_HOME="$NESTED_DIR/home/.local/state" XDG_RUNTIME_DIR="$NESTED_DIR/run" PATH=/usr/bin:/bin NERI_TEST_IPC=1 "$BIN" msg "$@" >/dev/null 2>&1; }
sample() { local p=$NESTED_SHELL_PID; echo "$(awk '/^Pss:/{print $2}' "/proc/$p/smaps_rollup") $(ls /proc/"$p"/task | wc -l) $(ls /proc/"$p"/fd | wc -l)"; }
read -r pss0 thr0 fd0 <<<"$(sample)"
echo "soak: start PSS ${pss0} kB, ${thr0} threads, ${fd0} files; $mins min"
end=$(( $(date +%s) + mins * 60 )); n=0
tabs=(look bar dock widgets system games keys diag updates)
while (( $(date +%s) < end )); do
  msg launcher; sleep 0.6; msg t:close; sleep 0.4
  msg "settings ${tabs[n % ${#tabs[@]}]}"; sleep 0.8; msg t:close; sleep 0.4
  msg "popup net"; sleep 0.4; msg t:close; sleep 0.3
  n=$((n + 1))
  (( n % 20 == 0 )) && echo "soak: $n rounds: $(sample)"
done
kill -0 "$NESTED_SHELL_PID" 2>/dev/null || { echo "✗ the shell died during the soak"; exit 1; }
read -r pss1 thr1 fd1 <<<"$(sample)"
echo "soak: end PSS ${pss1} kB, ${thr1} threads, ${fd1} files after $n rounds"
rc=0
(( pss1 * 100 > pss0 * 125 )) && { echo "✗ PSS grew from $pss0 to $pss1 kB"; rc=1; }
(( thr1 > thr0 + 2 )) && { echo "✗ threads grew from $thr0 to $thr1"; rc=1; }
(( fd1 > fd0 + 10 )) && { echo "✗ open files grew from $fd0 to $fd1"; rc=1; }
(( rc == 0 )) && echo "✓ no growth beyond the limits"
exit $rc
