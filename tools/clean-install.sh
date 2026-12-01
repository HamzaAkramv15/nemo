#!/usr/bin/env bash
# Install and uninstall in a clean Fedora container (podman), as an ordinary user with sudo, and diff the file system before and after:
# what an uninstall leaves behind is listed, nothing of the host is touched (the container has its own processes, home and /usr).
#   tools/clean-install.sh [image]        default fedora:latest; the repository is copied in read-only and built inside
# Output: the list of files added by the install, and of files still there after the uninstall (outside caches and package-manager state).
set -euo pipefail
ROOT="$(cd "$(dirname "$0")/.." && pwd)"
IMG="${1:-registry.fedoraproject.org/fedora:latest}"
command -v podman >/dev/null || { echo "clean-install: podman is needed" >&2; exit 2; }
OUT="${NEMO_CLEAN_OUT:-$(mktemp -d)}"
mkdir -p "$OUT"
podman run --rm -v "$ROOT:/src:ro,Z" -v "$OUT:/out:Z" "$IMG" bash -c '
set -uo pipefail
dnf -q -y install sudo git findutils rsync util-linux passwd >/dev/null 2>&1
useradd -m tester && echo "tester ALL=(ALL) NOPASSWD:ALL" >/etc/sudoers.d/tester
rsync -a --exclude target --exclude .git /src/ /home/tester/nemo/ && chown -R tester: /home/tester/nemo
snap() { find / -xdev \( -path /proc -o -path /sys -o -path /out -o -path /home/tester/nemo -o -path /var/cache -o -path /var/lib/dnf -o -path /var/log -o -path /tmp -o -path /root \) -prune -o -print 2>/dev/null | sort; }
snap >/out/before.txt
su tester -c "cd ~/nemo && NEMO_NO_COUNT=1 ./install.sh --yes --no-count --lang en --no-anim" >/out/install.log 2>&1; echo "install exit=$?" >>/out/install.log
snap >/out/after-install.txt
su tester -c "cd ~/nemo && ./install.sh --uninstall --yes --lang en" >/out/uninstall.log 2>&1; echo "uninstall exit=$?" >>/out/uninstall.log
snap >/out/after-uninstall.txt
comm -13 /out/before.txt /out/after-uninstall.txt | grep -v "^/home/tester/\.\(cache\|cargo\|rustup\)" >/out/left.txt
'
echo "results in $OUT: install.log uninstall.log before.txt after-install.txt after-uninstall.txt left.txt"
