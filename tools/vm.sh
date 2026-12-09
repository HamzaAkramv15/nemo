#!/usr/bin/env bash
# A throwaway Fedora VM for the proofs that must not run on a real machine (restart-time updates, the rename migration,
# fresh installs, uninstall). Headless QEMU/KVM from Fedora's cloud image, reached over ssh on localhost:2222.
#   tools/vm.sh up        start (creates the disk from the base image the first time)
#   tools/vm.sh ssh [cmd] a shell or one command in the VM (user «test», passwordless sudo)
#   tools/vm.sh push DIR  copy a folder into the VM's home (rsync over ssh)
#   tools/vm.sh save N / load N   qemu-img snapshots of the stopped disk (a known state to go back to)
#   tools/vm.sh down      shut it down;  tools/vm.sh wipe   delete the disk (the base image stays)
# Files live in ~/nemo-vm (base: fedora45.qcow2, checked against Fedora's CHECKSUM when downloaded). Nothing here touches
# the host's system: no root, user-mode networking, the VM sees only what is pushed into it.
set -euo pipefail
D="${NEMO_VM_DIR:-$HOME/nemo-vm}"
BASE="$D/fedora45.qcow2" DISK="$D/disk.qcow2" KEY="$D/id_vm" PIDF="$D/qemu.pid" PORT="${NEMO_VM_PORT:-2222}"
SSH=(ssh -i "$KEY" -p "$PORT" -o StrictHostKeyChecking=no -o UserKnownHostsFile=/dev/null -o LogLevel=ERROR -o ConnectTimeout=5 test@127.0.0.1)

running() { [[ -f $PIDF ]] && kill -0 "$(cat "$PIDF")" 2>/dev/null; }

seed() {
  [[ -f $KEY ]] || ssh-keygen -q -t ed25519 -N '' -f "$KEY"
  local s="$D/seed"
  mkdir -p "$s"
  printf 'instance-id: nemo-vm\nlocal-hostname: nemo-vm\n' >"$s/meta-data"
  cat >"$s/user-data" <<EOF
#cloud-config
users:
  - name: test
    sudo: ALL=(ALL) NOPASSWD:ALL
    groups: wheel
    shell: /bin/bash
    lock_passwd: false
    plain_text_passwd: test
    ssh_authorized_keys:
      - $(cat "$KEY.pub")
growpart: {mode: auto, devices: ['/']}
EOF
  genisoimage -quiet -output "$D/seed.iso" -volid cidata -joliet -rock "$s/user-data" "$s/meta-data"
}

up() {
  running && { echo "vm: already running"; return; }
  [[ -f $BASE ]] || { echo "vm: no base image at $BASE" >&2; exit 1; }
  if [[ ! -f $DISK ]]; then
    qemu-img create -q -f qcow2 -F qcow2 -b "$BASE" "$DISK" 40G
    seed
  fi
  qemu-system-x86_64 -enable-kvm -cpu host -smp 4 -m 6144 -daemonize -pidfile "$PIDF" -display none \
    -drive file="$DISK",if=virtio -drive file="$D/seed.iso",media=cdrom,readonly=on \
    -nic user,model=virtio-net-pci,hostfwd=tcp:127.0.0.1:"$PORT"-:22 -serial file:"$D/serial.log"
  for _ in $(seq 1 90); do
    "${SSH[@]}" true 2>/dev/null && { echo "vm: up (ssh -p $PORT test@127.0.0.1)"; return; }
    sleep 2
  done
  echo "vm: no ssh after 3 minutes (see $D/serial.log)" >&2
  exit 1
}

down() {
  running || { echo "vm: not running"; return; }
  "${SSH[@]}" sudo poweroff 2>/dev/null || true
  for _ in $(seq 1 30); do running || { echo "vm: down"; return; }; sleep 1; done
  kill "$(cat "$PIDF")" 2>/dev/null || true
}

case "${1:-}" in
  up) up ;;
  down) down ;;
  ssh) shift; exec "${SSH[@]}" "$@" ;;
  push) rsync -a --delete -e "ssh -i $KEY -p $PORT -o StrictHostKeyChecking=no -o UserKnownHostsFile=/dev/null -o LogLevel=ERROR" "${2%/}" test@127.0.0.1: ;;
  save) running && { echo "vm: stop it first (tools/vm.sh down)" >&2; exit 1; }; qemu-img snapshot -c "$2" "$DISK" ;;
  load) running && { echo "vm: stop it first (tools/vm.sh down)" >&2; exit 1; }; qemu-img snapshot -a "$2" "$DISK" ;;
  wipe) running && { echo "vm: stop it first" >&2; exit 1; }; rm -f "$DISK" "$D/seed.iso" ;;
  *) sed -n '2,10p' "$0"; exit 2 ;;
esac
