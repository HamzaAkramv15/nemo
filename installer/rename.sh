# Neri was called Nemo (and before that yami): an installation under an old name moves to the new one without losing anything.
# installer/legacy.sh handles yami → nemo; this file runs after it and handles nemo → neri, so a yami machine goes all the way.
# rename_migrate  (first, quiet): settings, state, cache and data folders move; niri's include line is rewritten; nothing stops
# rename_stop     (when the new shell starts): the old shell, agents and portal helper stop
# rename_cleanup  (after the new one is in place): the old commands, launchers, units and glue files go; `nemo` stays one release
#                 as a short note that points to `neri`
# All three are safe to run again and do nothing on a machine that never had the old name. Plan RB (specs/REBRAND-NERI.md).
# NOT TESTED ON A REAL LOGIN YET: the niri fork's session path moves here; prove it in a VM before any release.
# shellcheck shell=bash

rename_dirs() {
  RN_CFG="${XDG_CONFIG_HOME:-$HOME/.config}" RN_STATE="${XDG_STATE_HOME:-$HOME/.local/state}"
  RN_CACHE="${XDG_CACHE_HOME:-$HOME/.cache}" RN_DATA="${XDG_DATA_HOME:-$HOME/.local/share}"
}

rename_present() {
  rename_dirs
  [[ -e $BIN/nemo-shell || -d $RN_CFG/nemo || -d $RN_STATE/nemo ]]
}

# one line of a text file, only when it is exactly the old one (everything else in the file is the person's)
rename_line() { # file old new
  [[ -f $1 ]] && grep -qF -- "$2" "$1" && sed -i "s|$(printf '%s' "$2" | sed 's/[|&\\]/\\&/g')|$(printf '%s' "$3" | sed 's/[|&\\]/\\&/g')|g" "$1"
  return 0
}

# a folder's contents next to it under the new name, nothing overwritten, nothing removed from the old
rename_copy() { # old new
  [[ -d $1 ]] || return 0
  mkdir -p "$2"
  cp -an "$1"/. "$2"/ 2>/dev/null
  return 0
}

# the final move once no old shell runs: what it wrote after the copy (newer files) wins, stale copies go, old folders go
rename_settle() {
  rename_dirs
  local f
  pgrep -x nemo-shell >/dev/null && return 0
  for f in "$RN_CFG" "$RN_STATE" "$RN_CACHE" "$RN_DATA"; do
    [[ -d $f/nemo ]] || continue
    if [[ $f == "$RN_DATA" ]]; then LEGACY_EXCLUDE=src legacy_merge "$f/nemo" "$f/neri"; else legacy_merge "$f/nemo" "$f/neri"; fi
    [[ $f == "$RN_CFG" ]] && rm -rf "$f/nemo/niri"
    rename_drop_stale "$f/nemo" "$f/neri"
  done
  rename_paths
  return 0
}

rename_migrate() {
  rename_present || return 0
  local m
  # settings and state are COPIED, not moved: the old shell still runs and watches its files; seeing them vanish it resets
  # itself to the defaults and writes those back, which then won the merge as the «newer» file (found in a VM: a bar at the
  # bottom came back at the top). The real move (newer wins) is rename_settle, once the old shell has stopped
  rename_copy "$RN_CFG/nemo" "$RN_CFG/neri"
  rename_copy "$RN_STATE/nemo" "$RN_STATE/neri"
  legacy_merge "$RN_CACHE/nemo" "$RN_CACHE/neri"
  # src: the checkout this installer may be running from (the updater unpacks the release there) stays until it exits
  LEGACY_EXCLUDE=src legacy_merge "$RN_DATA/nemo" "$RN_DATA/neri"
  legacy_merge "$RN_DATA/fonts/nemo" "$RN_DATA/fonts/neri"
  legacy_merge "$RN_DATA/nemo-clip" "$RN_DATA/neri-clip"
  for m in "$RN_DATA"/neri/modules/nemo-*; do
    [[ -d $m ]] || continue
    [[ -e $RN_DATA/neri/modules/neri-${m##*/nemo-} ]] || mv "$m" "$RN_DATA/neri/modules/neri-${m##*/nemo-}"
  done
  [[ -f $RN_CFG/niri/.nemo && ! -e $RN_CFG/niri/.neri ]] && mv "$RN_CFG/niri/.nemo" "$RN_CFG/niri/.neri"
  # paths inside the settings (the wallpaper, a theme, a script folder): the folders moved, the values follow
  # (found in the VM: «wallpaper»: «~/.local/share/nemo/wallpapers/…» left the desktop black)
  rename_paths
  # setting values that carry the old name (the screenshot prefix; a palette named after it)
  rename_line "$RN_CFG/neri/shot.json" '"prefix": "nemo"' '"prefix": "neri"'
  rename_line "$RN_CFG/neri/shot.json" '"prefix": "yami"' '"prefix": "neri"'
  return 0
}

# niri's own config: the include line and the comment block Nemo wrote become Neri's (the shell would add a second block
# otherwise); the file under ~/.config/neri/niri is written by the new shell at its start
rename_niri_include() {
  rename_dirs
  local k="$RN_CFG/niri/config.kdl"
  [[ -f $k ]] || return 0
  rename_line "$k" '~/.config/nemo/niri/nemo.kdl' '~/.config/neri/niri/neri.kdl'
  rename_line "$k" '// nemo: its niri look, keys, window rules, colours and screens (~/.config/nemo/niri).' '// neri: its niri look, keys, window rules, colours and screens (~/.config/neri/niri).'
  rename_line "$k" '`nemo niri disconnect` takes these lines out.' '`neri niri disconnect` takes these lines out.'
  rename_line "$k" '// niri'"'"'s config: yours. nemo adds itself' '// niri'"'"'s config: yours. neri adds itself'
  rename_line "$k" 'written by the shell into ~/.config/nemo/niri' 'written by the shell into ~/.config/neri/niri'
  rename_line "$k" 'switched off in nemo'"'"'s settings' 'switched off in neri'"'"'s settings'
  return 0
}

rename_stop() {
  [[ -e $BIN/nemo-shell ]] || pgrep -x nemo-shell >/dev/null || return 0
  pkill -f 'until nemo-shell' 2>/dev/null
  pkill -x nemo-shell 2>/dev/null
  pkill -x nemo-agents 2>/dev/null
  pkill -f "nemo-files --portal" 2>/dev/null
  sleep 0.3
  rename_settle
  return 0
}

rename_cleanup() {
  rename_dirs
  local g f
  [[ -x $BIN/neri-shell ]] || return 0
  rm -f "$BIN"/nemo-shell "$BIN"/nemo-files "$BIN"/nemo-view "$BIN"/nemo-play "$BIN"/nemo-shot "$BIN"/nemo-agents "$BIN"/nemo-game \
    "$BIN"/nemo-updates "$BIN"/nemo-greet "$BIN"/nemo-setup "$BIN"/nemo-fedora-update "$BIN"/nemo-session-watch "$BIN"/nemo-monitor
  # `nemo` for one release: says the new name and does what was asked
  if [[ -L $BIN/nemo || -f $BIN/nemo ]]; then
    rm -f "$BIN/nemo"
    printf '%s\n' '#!/bin/sh' 'echo "Nemo is called Neri now: use «neri $*»" >&2' 'exec neri "$@"' >"$BIN/nemo"
    chmod 755 "$BIN/nemo"
  fi
  for g in nemo-safe-update.timer nemo-safe-update.service nemo-session-watch.service nemo-monitor-collector.service nemo-shell.service; do
    systemctl --user disable --now "$g" 2>/dev/null
  done
  rm -f "$RN_CFG/systemd/user/nemo-monitor-collector.service" "$RN_CFG/systemd/user/default.target.wants/nemo-monitor-collector.service"
  rm -f "$RN_DATA"/applications/nemo-{files,view,play,shot,monitor,game}.desktop "$RN_DATA"/icons/hicolor/scalable/apps/nemo-{files,view,play,shot}.svg \
    "$RN_DATA/xdg-desktop-portal/portals/nemo-agents.portal" "$RN_DATA/xdg-desktop-portal/portals/nemo.portal" \
    "$RN_DATA/dbus-1/services/org.freedesktop.impl.portal.desktop.nemoagents.service" "$RN_DATA/dbus-1/services/org.freedesktop.impl.portal.desktop.nemo.service" \
    "$RN_CFG/environment.d/60-nemo-path.conf" "$RN_CFG/fontconfig/conf.d/50-nemo-pixel.conf" "$RN_CFG/autostart/nemo-shell.desktop" \
    "$RN_CFG/systemd/user/niri.service.d/60-nemo-path.conf" "$RN_CFG/systemd/user/niri.service.d/65-nemo-session-watch.conf" \
    "$RN_CFG/systemd/user/niri.service.d/66-nemo-no-restart-on-update.conf" "$RN_CFG/systemd/user/nemo-session-watch.service" \
    "$RN_CFG/systemd/user/nemo-shell.service" "$RN_CFG/systemd/user/nemo-session.target" "$RN_CFG/systemd/user/nemo-safe-update.timer" \
    "$RN_CFG/systemd/user/nemo-safe-update.service" "$RN_CFG/qt6ct/qss/nemo.qss" "$RN_CFG/qt6ct/colors/nemo.conf" "$RN_CFG/btop/themes/nemo.theme"
  find "$RN_DATA/icons" -maxdepth 1 -type d -regextype posix-extended -regex '.*/nemo-[0-9a-f]{6}(-l)?' -exec rm -rf {} + 2>/dev/null
  # kitty and GTK: the include of the old file becomes the include of the new one
  if [[ -f $RN_CFG/kitty/kitty.conf ]] && grep -qx 'include nemo.conf' "$RN_CFG/kitty/kitty.conf"; then
    install -Dm644 "$ROOT/config/kitty/neri.conf" "$RN_CFG/kitty/neri.conf"
    sed -i 's/^include nemo\.conf$/include neri.conf/; s/^# NEMO:/# NERI:/' "$RN_CFG/kitty/kitty.conf"
    rm -f "$RN_CFG/kitty/nemo.conf"
  fi
  for g in "$RN_CFG/gtk-3.0" "$RN_CFG/gtk-4.0"; do
    rm -f "$g/nemo.css"
    [[ -f $g/gtk.css ]] && sed -i '/^@import url("nemo.css");$/d; /^\/\* nemo: its colours live in nemo.css/d' "$g/gtk.css"
  done
  rename_niri_fork
  # the patched niri: its folder and the session drop-in that starts it move together, only once the new session script is
  # there (a drop-in pointing at a missing script would stop the next login; session.sh falls back to the packaged niri)
  if [[ -x $HOME/.local/lib/neri-niri/session && -f $RN_CFG/systemd/user/niri.service.d/neri-niri.conf ]]; then
    rm -f "$RN_CFG/systemd/user/niri.service.d/nemo-niri.conf"
    rm -rf "$HOME/.local/lib/nemo-niri"
  fi
  rm -rf "$HOME/.local/lib/nemo"
  # old folders: only once no old shell runs (rename_stop calls it again after stopping one)
  rename_settle
  rename_niri_include
  # a settings file the old shell rewrote during the build came over with the old paths again
  rename_paths
  # the release signing key lived in the settings folder and moved with it: git's pointer to it follows (maintainers only)
  local sk
  sk="$(git config --global --get user.signingkey 2>/dev/null)"
  [[ $sk == *"/.config/nemo/"* ]] && git config --global user.signingkey "${sk/\/.config\/nemo\//\/.config\/neri\/}"
  rm -f "$RN_CFG"/kitty/nemo-{colors,font,shell}.conf "$RN_CFG"/fastfetch/nemo-logo.{txt,png} "$RN_DATA/color-schemes/Nemo.colors" "$RN_CFG/niri/nemo.kdl" "$RN_CFG/neri/niri/nemo.kdl"
  rm -rf "$RN_CFG/qt6ct/qss/nemo"
  for f in "$RN_CFG/mimeapps.list" "$RN_DATA/applications/mimeapps.list"; do
    [[ -f $f ]] && sed -i 's/nemo-\(files\|view\|play\|shot\)\.desktop/neri-\1.desktop/g' "$f"
  done
  systemctl --user daemon-reload 2>/dev/null
  return 0
}

# the patched niri under the new name without a rebuild: copy the build, point `current` at the copy, rewrite the session
# script's paths, write the new drop-in. The old ones stay until all of that is there (rename_cleanup removes them after)
rename_niri_fork() {
  local old="$HOME/.local/lib/nemo-niri" new="$HOME/.local/lib/neri-niri" d="$RN_CFG/systemd/user/niri.service.d" rev
  [[ -d $old && ! -e $new && -f $d/nemo-niri.conf ]] || return 0
  cp -a "$old" "$new.tmp" || { rm -rf "$new.tmp"; return 0; }
  rev="$(readlink "$old/current")"
  rev="${rev##*/}"
  [[ -n $rev && -d $new.tmp/$rev ]] && ln -sfn "$new/$rev" "$new.tmp/current"
  [[ -f $new.tmp/session ]] && sed -i 's|/nemo-niri/|/neri-niri/|g; s|nemo/niri/rules.kdl|neri/niri/rules.kdl|; s|niri/nemo-fx.kdl|niri/neri-fx.kdl|; s|nemo-niri:|neri-niri:|g; s|# nemo-niri session|# neri-niri session|' "$new.tmp/session"
  [[ -f $new.tmp/nemo-niri.sh ]] && mv "$new.tmp/nemo-niri.sh" "$new.tmp/neri-niri.sh"
  mv "$new.tmp" "$new" || return 0
  [[ -x $new/session ]] || return 0
  sed 's|/nemo-niri/session|/neri-niri/session|; s|^# nemo:|# neri:|; s|nemo-niri.sh off|neri-niri.sh off|; s|runs nemo-niri|runs neri-niri|' "$d/nemo-niri.conf" >"$d/neri-niri.conf.tmp" && mv "$d/neri-niri.conf.tmp" "$d/neri-niri.conf"
  return 0
}

# files under OLD that also exist under NEW (and are not newer: legacy_merge moved those): removed; empty folders too
rename_drop_stale() { # old new
  local e
  [[ -d $1 ]] || return 0
  for e in "$1"/* "$1"/.[!.]*; do
    [[ -e $e || -L $e ]] || continue
    [[ ${e##*/} == src && $1 == */share/nemo ]] && continue
    if [[ -d $e && ! -L $e ]]; then rename_drop_stale "$e" "$2/${e##*/}"
    elif [[ -e $2/${e##*/} ]]; then rm -f "$e"; fi
  done
  rmdir "$1" 2>/dev/null
  return 0
}

rename_paths() {
  local j
  for j in "$RN_CFG"/neri/*.json "$RN_STATE"/neri/*.json; do
    [[ -f $j ]] && grep -qE 'nemo|yami' "$j" && sed -i 's#\(\.config\|\.local/share\|\.local/state\|\.cache\)/\(nemo\|yami\)/#\1/neri/#g; s#github\.com/HamzaAkramv15/nemo\.git#github.com/HamzaAkramv15/neri.git#g' "$j"
  done
  return 0
}

# at the end of the installer's run (its EXIT trap): the source checkout moves into the new data folder, the old data folder
# goes, and the paths recorded for the updater (install.json) point to the new place. Until now the installer could still
# read its own files. Found with the real updater in a VM: moving src at the start cut the running installer off from itself
# (installer/ui.sh: No such file) and left a half-migrated machine
rename_finish() {
  rename_dirs
  rename_login
  local old="$RN_DATA/nemo" new="$RN_DATA/neri"
  rename_settle
  [[ -d $old/src ]] || return 0
  [[ -x $BIN/neri-shell ]] || return 0
  mkdir -p "$new"
  rm -rf "$new/src"
  mv "$old/src" "$new/src" || return 0
  rename_drop_stale "$old" "$new"
  rmdir "$old" 2>/dev/null
  rename_paths
  return 0
}

# the login screen (greetd) is root's: its config points at /usr/local/lib/nemo/greet-session. Switched only when the new
# pieces are already installed (neri-greet and neri/greet-session) and sudo works without asking; the old pieces then go.
# Without that nothing is touched: the old login screen keeps working (it needs nothing from the user's folders to log in)
rename_login() {
  local cfg=/etc/greetd/config.toml su=""
  # the new pieces must be in place before anything old goes
  [[ -x /usr/local/lib/neri/greet-session && -x /usr/local/bin/neri-greet ]] || return 0
  [[ -d /usr/local/lib/nemo || -e /usr/local/bin/nemo-greet || -f $cfg.nemo-orig || -d /var/lib/nemo-greet ]] || grep -qs 'nemo/greet-session' "$cfg" || return 0
  if ((EUID != 0)); then
    command -v sudo >/dev/null && sudo -n true 2>/dev/null || return 0
    su="sudo -n"
  fi
  if grep -qs 'nemo/greet-session' "$cfg"; then
    $su sed -i 's#/usr/local/lib/nemo/greet-session#/usr/local/lib/neri/greet-session#; s#^\# nemo:#\# neri:#' "$cfg" || return 0
  fi
  # the saved original of the person's own login setup: the older one (nemo-orig) is the true one; a neri-orig made from
  # the nemo config by an installer that did not know it is a stand-in for it
  if [[ -f $cfg.nemo-orig ]]; then
    $su mv -f "$cfg.nemo-orig" "$cfg.neri-orig"
  fi
  [[ -d /var/lib/nemo-greet && ! -e /var/lib/neri-greet ]] && $su mv /var/lib/nemo-greet /var/lib/neri-greet
  $su rm -rf -- /usr/local/bin/nemo-greet /usr/local/lib/nemo /usr/local/share/nemo-greet /var/lib/nemo-greet /usr/share/icons/nemo-cursor /usr/share/sddm/themes/nemo /etc/sddm.conf.d/zz-nemo.conf /etc/sddm.conf.d/10-nemo.conf
  return 0
}
