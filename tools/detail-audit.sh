#!/usr/bin/env bash
# Detail audit: places that show a nothing-to-show message as a bare line of text instead of the shared empty state (an icon, a sentence,
# a hint, an action: neri_px::states), and places that match a query by hand instead of with neri_px::matchx. The count may only fall
# (standard S-3 and the detail standard S-2).
#   tools/detail-audit.sh            check against tools/detail-audit-baseline
#   tools/detail-audit.sh --list     every place
#   tools/detail-audit.sh --update   record the count (only after fixing some)
set -uo pipefail
ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
BASE="$ROOT/tools/detail-audit-baseline"
cd "$ROOT/shell/src" || exit 1
list() {
  # a bare line: text_in / text_center / wrap with a sentence that says "nothing", not routed through the shared states
  grep -nE '(text_center|text_in|ui\.text|wrap)\(.*"[^"]*(ничего не нашл|ничего нет|пусто|пуст |нет картинок|не нашлось|не найден|нет сети)[^"]*"' --include='*.rs' -r . |
    grep -vE '^\./(i18n[a-z_]*|shot|gallery)\.rs:|// i18n-ok|assert' | sed 's/^/empty-state: /'
  # a query matched by hand
  grep -nE 'to_lowercase\(\)\.contains\(' --include='*.rs' -r . | grep -vE '^\./(i18n[a-z_]*|shot|gallery|setindex_data)\.rs:|assert|#\[test\]' | sed 's/^/by-hand-match: /'
}
n="$(list | wc -l)"
want="$(cat "$BASE" 2>/dev/null || echo 0)"
case "${1:-}" in
  --list) list | cut -c1-170; echo "total: $n"; exit 0 ;;
  --update) echo "$n" >"$BASE"; echo "baseline set to $n"; exit 0 ;;
esac
if ((n > want)); then
  list | cut -c1-170
  printf '\e[31m✗ detail audit: %d places, the baseline allows %d (use neri_px::states and neri_px::matchx)\e[0m\n' "$n" "$want"
  exit 1
elif ((n < want)); then
  printf '\e[32m✓ detail audit: %d places (baseline %d: lower it with tools/detail-audit.sh --update)\e[0m\n' "$n" "$want"
else
  printf '\e[32m✓ detail audit: %d places, as recorded\e[0m\n' "$n"
fi
