#!/bin/sh
# the history watcher's command with stand-ins: a normal copy is stored, a password manager's is not
d=$(mktemp -d); trap 'rm -f "$d"/*; rmdir "$d"' EXIT
printf '#!/bin/sh\ncat >> %s/stored\n' "$d" > $d/cliphist
printf '#!/bin/sh\ncat %s/types\n' "$d" > $d/wl-paste
chmod +x $d/cliphist $d/wl-paste
run() { PATH=$d:$PATH sh -c "wl-paste --list-types | grep -qx x-kde-passwordManagerHint && exit 0; exec cliphist store" <<< "$1"; }
printf 'text/plain\n' > $d/types; run "plain text"
printf 'text/plain\nx-kde-passwordManagerHint\n' > $d/types; run "hunter2"
printf 'text/plain\n' > $d/types; run "more text"
[ "$(cat $d/stored | tr '\n' '|')" = "plain text|more text|" ] && echo PASS || { echo FAIL; cat $d/stored; }
