#!/usr/bin/env bash
# The nemo → neri migration (installer/rename.sh) in a throwaway HOME, with a stand-in for the old shell still running:
#   settings are copied first (the old shell must never see its file vanish), what it writes meanwhile wins at the end,
#   the installer's own folder (src) stays until the installer exits, old folders go, paths in settings follow.
# Nothing here touches the real HOME: everything is under one mktemp folder that is removed by its exact name.
set -uo pipefail
ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
T="$(mktemp -d "${TMPDIR:-/tmp}/neri-test-rename.XXXXXX")"
trap 'kill "${OLD:-0}" 2>/dev/null; rm -rf -- "${T:?}"' EXIT
fails=0
check() { if "$@"; then printf '  ok   %s\n' "$DESC"; else printf '  FAIL %s\n' "$DESC"; fails=$((fails + 1)); fi; }
H="$T/home"
mkdir -p "$H/.local/bin" "$H/.config/nemo/niri" "$H/.local/state/nemo" "$H/.local/share/nemo/src/installer" "$H/.local/share/nemo/wallpapers" "$T/fb"
printf '#!/bin/sh\n' >"$T/fb/systemctl"
chmod +x "$T/fb/systemctl"
cp "$(command -v sleep)" "$H/.local/bin/nemo-shell" # a process named nemo-shell: the old shell, alive
echo '{"barPos":"bottom","wallpaper":"~/.local/share/nemo/wallpapers/a.png"}' >"$H/.config/nemo/shell.json"
echo "echo ui" >"$H/.local/share/nemo/src/installer/ui.sh"
echo w >"$H/.local/share/nemo/wallpapers/a.png"
echo "{\"src\":\"$H/.local/share/nemo/src\",\"repo\":\"https://github.com/HamzaAkramv15/nemo.git\"}" >"$H/.local/state/nemo/install.json"
export HOME="$H" PATH="$T/fb:/usr/bin:/bin"
BIN="$H/.local/bin"
ROOT_INSTALLER="$H/.local/share/nemo/src"
# shellcheck source=/dev/null
. "$ROOT/installer/legacy.sh"
# shellcheck source=/dev/null
. "$ROOT/installer/rename.sh"
"$BIN/nemo-shell" 300 &
OLD=$!
sleep 0.3

echo "migration tests (installer/rename.sh)"
rename_migrate
DESC="settings are copied, the old file is still there" check test -f "$H/.config/nemo/shell.json" -a -f "$H/.config/neri/shell.json"
DESC="paths in the copy follow the new folder" check grep -q '.local/share/neri/wallpapers' "$H/.config/neri/shell.json"
DESC="the installer's own folder is untouched" check test -f "$ROOT_INSTALLER/installer/ui.sh"

printf '#!/bin/sh\n' >"$BIN/neri-shell"
chmod +x "$BIN/neri-shell"
rename_cleanup
DESC="old settings stay while the old shell runs" check test -d "$H/.config/nemo"
DESC="the installer's own folder is still there after cleanup" check test -f "$ROOT_INSTALLER/installer/ui.sh"

sleep 1
echo '{"barPos":"top","late":1}' >"$H/.config/nemo/shell.json" # the old shell wrote this meanwhile
rename_stop
DESC="old settings folder is gone once the old shell is stopped" check test ! -d "$H/.config/nemo"
DESC="what the old shell wrote last wins" check grep -q '"late":1' "$H/.config/neri/shell.json"

rename_finish
DESC="the installer's folder moved into the new data folder" check test -f "$H/.local/share/neri/src/installer/ui.sh"
DESC="the old data folder is gone" check test ! -d "$H/.local/share/nemo"
DESC="the update record points to the new folder and repository" check grep -q "neri/src.*neri.git" "$H/.local/state/neri/install.json"

# ── a machine still on the oldest layout (yami): both hops in one run, ending in the neri folders ──
echo "two hops (yami → nemo → neri)"
H2="$T/home2"
mkdir -p "$H2/.local/bin" "$H2/.config/yami" "$H2/.local/state/yami" "$H2/.local/share/yami/wallpapers"
echo '{"barPos":"left","wallpaper":"~/.local/share/yami/wallpapers/a.png"}' >"$H2/.config/yami/shell.json"
echo w >"$H2/.local/share/yami/wallpapers/a.png"
printf '#!/bin/sh\n' >"$H2/.local/bin/yami-shell"
chmod +x "$H2/.local/bin/yami-shell"
(
  export HOME="$H2"
  BIN="$H2/.local/bin"
  legacy_migrate
  printf '#!/bin/sh\n' >"$BIN/nemo-shell"
  chmod +x "$BIN/nemo-shell"
  rename_migrate
  printf '#!/bin/sh\n' >"$BIN/neri-shell"
  chmod +x "$BIN/neri-shell"
  rename_cleanup
  rename_finish
)
DESC="the settings arrive in the neri folder" check test -f "$H2/.config/neri/shell.json"
DESC="the bar position survived both hops" check grep -q '"barPos":"left"' "$H2/.config/neri/shell.json"
DESC="the wallpaper path points into the neri folder" check grep -q '.local/share/neri/wallpapers/a.png' "$H2/.config/neri/shell.json"
DESC="the wallpaper file arrived" check test -f "$H2/.local/share/neri/wallpapers/a.png"
DESC="no yami or nemo folders are left" check test ! -e "$H2/.config/yami" -a ! -e "$H2/.config/nemo" -a ! -e "$H2/.local/share/yami" -a ! -e "$H2/.local/share/nemo"

if ((fails)); then
  echo "$fails check(s) failed"
  exit 1
fi
echo "all migration checks passed"
