# System snapshots before updates (snapper): offered on a btrfs root, never forced, never with --yes.
#   ./install.sh --snapshots      set it up now (asks for the administrator password once)
# What is set up: snapper's «root» config for / (the user may use it: ALLOW_USERS), no timeline (a snapshot only when asked: before
# an update), few and small (10 numbered, 5 important, at most a quarter of the disk, a fifth must stay free), the cleanup timer;
# on Fedora's dnf5 also a hook that takes a snapshot before and after every transaction, so updates run by hand are covered too.
# Neri's updater takes its own «important» snapshot before it schedules a system update (neri-updates schedule).
# Home is never in these snapshots. The installer never rolls anything back by itself: see docs/VALIDATION.md.
# shellcheck shell=bash

snapshots_possible() {
  [[ $(findmnt -no FSTYPE / 2>/dev/null) == btrfs ]] && ((SUDO)) && [[ -n ${SU:-} ]] && case $PM in dnf | pacman | apt | zypper) true ;; *) false ;; esac
}

snapshots_ready() {
  command -v snapper >/dev/null 2>&1 && [[ -f /etc/snapper/configs/root ]]
}

snapshots_setup() {
  local me="${USER:-$(id -un)}"
  say "$(t "снимки системы перед обновлениями (snapper)" "system snapshots before updates (snapper)" "snapshots do sistema antes das atualizações (snapper)")"
  case $PM in
    dnf) pm_install snapper $(rpm -q libdnf5 >/dev/null 2>&1 && echo libdnf5-plugin-actions) || return 1 ;;
    *) pm_install snapper || return 1 ;;
  esac
  [[ -f /etc/snapper/configs/root ]] || $SU snapper -c root create-config / || return 1
  $SU snapper -c root set-config "ALLOW_USERS=$me" TIMELINE_CREATE=no NUMBER_LIMIT=10 NUMBER_LIMIT_IMPORTANT=5 SPACE_LIMIT=0.25 FREE_LIMIT=0.2 || return 1
  $SU systemctl enable --now snapper-cleanup.timer >/dev/null 2>&1
  $SU systemctl disable --now snapper-timeline.timer >/dev/null 2>&1
  # the hook for dnf5: before and after every transaction, also for updates run by hand
  if [[ $PM == dnf ]] && rpm -q libdnf5 >/dev/null 2>&1; then
    local f=/etc/dnf/libdnf5-plugins/actions.d/snapper.actions
    $SU mkdir -p "${f%/*}"
    printf '%s\n' \
      "# Neri: a snapper snapshot before and after every dnf transaction (also updates run by hand in a terminal)" \
      "pre_transaction::::/usr/bin/sh -c echo\\ \"tmp.cmd=\$(ps\\ -o\\ command\\ --no-headers\\ -p\\ '\${pid}')\"" \
      "pre_transaction::::/usr/bin/sh -c echo\\ \"tmp.snapper_pre_number=\$(snapper\\ -c\\ root\\ create\\ -t\\ pre\\ -c\\ number\\ -p\\ -d\\ '\${tmp.cmd}')\"" \
      "post_transaction::::/usr/bin/sh -c [\\ -n\\ \"\${tmp.snapper_pre_number}\"\\ ]\\ &&\\ snapper\\ -c\\ root\\ create\\ -t\\ post\\ -c\\ number\\ --pre-number\\ \"\${tmp.snapper_pre_number}\"\\ -d\\ \"\${tmp.cmd}\"\\ ;\\ echo\\ tmp.snapper_pre_number\\ ;\\ echo\\ tmp.cmd" \
      | $SU tee "$f" >/dev/null
  fi
  say "$(t "готово: перед обновлением системы делается снимок; вернуть файлы: sudo snapper -c root undochange N..0 /путь" "done: a snapshot is taken before a system update; files come back with: sudo snapper -c root undochange N..0 /path" "pronto: um snapshot é feito antes de atualizar o sistema; arquivos voltam com: sudo snapper -c root undochange N..0 /caminho")"
}

# the end of an interactive install: one question, default no
snapshots_offer() {
  ((YES)) && return 0
  snapshots_possible && ! snapshots_ready || return 0
  printf '\n'
  local a
  read -r -p "  $(t "Включить снимки системы перед обновлениями (snapper)? [y/N] " "Turn on system snapshots before updates (snapper)? [y/N] " "Ativar snapshots do sistema antes das atualizações (snapper)? [y/N] ")" a </dev/tty || return 0
  [[ $a == [yYдД]* ]] || { say "$(t "потом: ./install.sh --snapshots" "later: ./install.sh --snapshots" "depois: ./install.sh --snapshots")"; return 0; }
  snapshots_setup || warn "$(t "снимки не настроены: смотри журнал" "snapshots were not set up: see the log" "os snapshots não foram configurados: veja o registro")"
}
