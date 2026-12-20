## First Light

A 13.5 KiB Rust kernel with its own BIOS boot sector, serial and VGA console,
PS/2 input and a bounded, confirmation-based command engine.

Start with **wildlight-0.0.1-x86_64.iso** in a legacy BIOS VM. Use **help**
or try **task test**, **yes**, **ls**. All data is temporary.

Verified on QEMU 11.1.2 TCG with 16 MiB RAM. All five boot media passed
the same serial test. The ISO also passed a PS/2 keyboard test. ELF and BIN
are development payloads. No Android, ARM, ESP32 or UEFI support yet.

[Boot guide](https://github.com/Nec0ti/wildlight-os/blob/v0.0.1/README.md) · [Türkçe](https://github.com/Nec0ti/wildlight-os/blob/v0.0.1/docs/TR.md) · [License](https://github.com/Nec0ti/wildlight-os/blob/v0.0.1/LICENSE)
