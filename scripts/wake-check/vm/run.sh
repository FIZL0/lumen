#!/bin/sh
# Starts the virtual computer. /io is shared with scripts/wake-vm-check.sh (sockets and logs); /state is the Test
# host's state, copied in so that lumen's Pairing holds. Environment: GUEST_IP (with /24), GUEST_PORT, GUEST_MAC.
# The board is pc, not q35: on q35 (QEMU 10.2.1) only the first suspend works, and each later one ends at once.
set -eu
umask 0
cp -a /state /guest/state
truncate -s 6G /disk.img
mkfs.ext4 -q -d /guest /disk.img
exec qemu-system-x86_64 -machine pc,accel=kvm -cpu host -smp 4 -m 2048 -display none -vga none -no-reboot \
  -global PIIX4_PM.disable_s3=0 \
  -kernel /guest/boot/vmlinuz -initrd /guest/boot/initrd.img \
  -append "root=/dev/vda rw console=ttyS0 init=/sbin/lumen-guest-init mem_sleep_default=deep net.ifnames=0 lumen_ip=$GUEST_IP lumen_port=$GUEST_PORT" \
  -drive file=/disk.img,format=raw,if=virtio,cache=unsafe \
  -netdev dgram,id=lan,local.type=unix,local.path=/io/computer.sock,remote.type=unix,remote.path=/io/card.sock \
  -device "e1000,netdev=lan,mac=$GUEST_MAC" \
  -serial file:/io/console.log \
  -chardev socket,id=commands,path=/io/commands.sock,server=on,wait=off -serial chardev:commands \
  -qmp unix:/io/qmp.sock,server=on,wait=off
