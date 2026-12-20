---
title: Testing and recovery
---
# Verification and recovery

Use an x86-64 Linux host with Rust, GNU binutils, Bash, Python 3, QEMU system emulators, qemu-img, xorriso, ld.lld and llvm-objcopy. Match the Rust ARM target to the compiler. See [build notes](https://github.com/elvi-systems/wildlight-os#build-and-test).

## Build both targets

```sh
rustup target add aarch64-unknown-none-softfloat
./build.sh
./arm64.sh
(cd dist && sha256sum -c SHA256SUMS)
tools/units.sh
```

## Run the guests

```sh
set -e
for suite in smoke persistence agents runtime arm ipc user preempt network udp modules edge keyboard
do
  python3 -B tools/$suite.py
done
```

The edge test checks the 2 MiB profile. The UDP test supplies a local DNS responder. Network tests use ephemeral ports. For an idle comparison place the previous raw image in dist and run python3 -B tools/runtime.py --compare.

## Recover safely

If the console reports a disk fault, stop issuing writes. Shut down the VM, keep the original disk untouched and inspect a copy. Check info and df after reboot. The [FS guide](FS.md) explains redundant sectors. A RAM-only boot cannot persist changes. When a module reports conflict, inspect the local script before removing it.
