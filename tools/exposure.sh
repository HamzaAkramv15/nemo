#!/usr/bin/env bash
# Exposure ratchet: every colour that is written into the shell's code instead of coming from the theme is a colour the
# person cannot change from the Look editor (project rule 10: everything customizable). This counts them; the count may
# only go down. Fix one by taking the colour from `ui.t` (the theme), then lower the baseline.
#   tools/exposure.sh            check against tools/exposure-baseline
#   tools/exposure.sh --list     every place, to work through
#   tools/exposure.sh --update   record the current count (only after fixing some)
# shot.rs (sample data for pictures) and the palette tables themselves are not counted.
set -uo pipefail
ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
BASE="$ROOT/tools/exposure-baseline"
cd "$ROOT/shell/src" || exit 1
list() { grep -nE 'C::hex\(0x[0-9a-fA-F]{6,8}\)|[^A-Za-z_]C\(0x[0-9a-fA-F]{6,8}\)' --include='*.rs' -r . | grep -vE '^\./(shot|theme|palettes?|i18n[a-z_]*)\.rs:'; }
n="$(list | wc -l)"
want="$(cat "$BASE" 2>/dev/null || echo 0)"
case "${1:-}" in
  --list) list; echo "total: $n"; exit 0 ;;
  --update) echo "$n" >"$BASE"; echo "baseline set to $n"; exit 0 ;;
esac
if ((n > want)); then
  list
  printf '\e[31m✗ exposure: %d colours written into the code, the baseline allows %d (take them from the theme: ui.t)\e[0m\n' "$n" "$want"
  exit 1
elif ((n < want)); then
  printf '\e[32m✓ exposure: %d colours in the code (baseline %d: lower it with tools/exposure.sh --update)\e[0m\n' "$n" "$want"
else
  printf '\e[32m✓ exposure: %d colours in the code, as recorded\e[0m\n' "$n"
fi
