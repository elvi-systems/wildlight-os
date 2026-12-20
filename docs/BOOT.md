---
title: First boot
---
# First boot

Install QEMU with the system emulator for your chosen guest. Download the files below from [the 0.1.0 release](https://github.com/elvi-systems/wildlight-os/releases/tag/v0.1.0). Run the command in the download folder.

## x86-64

Use the raw image for a legacy BIOS guest. Snapshot mode discards changes on exit.

```sh
qemu-system-x86_64 -m 2 -smp 1 -nographic -nic none \
  -drive file=wildlight-0.1.0-x86_64.img,format=raw,if=ide,snapshot=on
```

## ARM64

Use a Cortex-A53 with GICv2 and a separate disk.

```sh
qemu-system-aarch64 -M virt,gic-version=2 -cpu cortex-a53 -m 2 -smp 1 \
  -nographic -nic none -kernel wildlight-0.1.0-aarch64.elf \
  -global virtio-mmio.force-legacy=false \
  -drive file=wildlight-0.1.0-data.img,format=raw,if=none,id=wl,snapshot=on \
  -device virtio-blk-device,drive=wl
```

## At the prompt

```text
info
mem
module install bookmark
yes
invoke 1 bookmark mark|
idle
```

Look for a JSON object with action mark. The final command shows tickless idle. Exit QEMU with Ctrl+A, then X. To persist changes, first copy the disk, change the file name in the command and remove snapshot=on with its preceding comma. Never share one writable disk between two live guests.

Next, try the [serial protocol](API.md).
