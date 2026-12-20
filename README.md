# Wildlight OS

**0.0.1 · First Light** | [Downloads](https://github.com/Nec0ti/wildlight-os/releases/tag/v0.0.1) | [Türkçe](docs/TR.md)

Wildlight is an experimental freestanding Rust operating system for local agent
research. This first release boots its own kernel in an x86-64 BIOS VM. The
13.5 KiB flat kernel includes both license notices. No host OS, heap, network
or external model is needed inside the guest.

![VGA capture from the ISO keyboard test](docs/boot.png)

## Boot

Download the ISO. Select legacy BIOS, one x86-64 CPU, 16 MiB RAM and an
emulated CD drive. With QEMU, run in the directory containing the ISO.

```sh
qemu-system-x86_64 -m 16 -boot d -cdrom wildlight-0.0.1-x86_64.iso -display none -serial stdio
```

Use Ctrl+A then X to exit QEMU. For VGA and PS/2 keyboard input omit
`-display none -serial stdio`. The keyboard supports basic unshifted US keys.
Use ASCII in the shell. Only run in a disposable VM. No UEFI support.

| File | Use |
|---|---|
| ISO | El Torito boot CD with floppy emulation |
| IMG | 1.44 MiB raw image, tested as IDE disk |
| QCOW2, VDI, VMDK | Alternative virtual disks, tested with QEMU IDE |
| ELF, BIN | Kernel symbols and flat payload for development, require the loader |
| SHA256SUMS | Verify downloaded artifacts with sha256sum -c --ignore-missing SHA256SUMS |

## Try an intent

```text
note check the battery
cancel
task measure idle power
yes
ls
info
```

The parser only accepts `note TEXT`, `task TEXT` and `mark`. A mark is an
ordered marker without a clock. A new proposal replaces the pending action.
`yes` commits once. `cancel` discards it. Try `help`, `clear` or `halt`.
All 16 slots (96 payload bytes each) disappear at reset. This is a
deterministic prototype. There is no speech recognition or AI inference yet.

## Design and limits

* [BIOS loader](src/boot.S) loads the kernel at 0x10000 and identity maps
  the first 2 MiB. [Kernel](src/main.rs) uses VGA, COM1 and PS/2. HLT waits
  between PIT ticks at about 40 Hz. Power has not been measured.
* [Intent engine](src/engine.rs) uses fixed storage and contains no x86 I/O.
  Future ports should supply their own board initialization and event sources.
* Single privilege level, no isolation, persistent filesystem, encryption,
  Android integration, ARM or ESP32 port. Never use sensitive data here.
* Next experiments include power measurements, a persistent record log
  and a hardware-independent event interface.

## Build and test

On x86-64 Linux use Rust (tested with 1.99.1, x86_64-unknown-linux-gnu),
GNU binutils, Bash, coreutils, xorriso, QEMU with qemu-img and Python 3.
The host toolchain links Rust core into a freestanding kernel with a custom
linker script. The build does not need a package registry.

```sh
./build.sh
rustc --edition=2021 --test src/engine.rs -o build/unit && build/unit
python3 tools/smoke.py
python3 tools/keyboard.py
(cd dist && sha256sum -c SHA256SUMS)
```

## License

[Elvi Community License 1.0](LICENSE) permits commercial use and requires
sharing the editable source of distributed modifications. The license
also covers repair, local operation and personal data export. It is a
custom license, with no claim of OSI approval or legal review.
Rust runtime portions retain the [Rust MIT notice](notices/Rust-MIT.txt).
