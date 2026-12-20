---
title: Persistent storage
---
# Wildlight FS v1

Fixed 512-byte sectors. x86 uses ATA PIO on the primary IDE master.
ARM64 uses a modern VirtIO MMIO block device.
LBA 255 starts with WILDLIGHT-FS-01! and ends in CRC32. Missing or
unrecognized headers select volatile mode. No implicit formatting occurs.

Slot i occupies LBAs 256 + 2i and 257 + 2i. All integers use little endian.

| Bytes | Field |
|---|---|
| 0–3 | WLF1 |
| 4–7 | generation, parity selects physical copy |
| 8 | slot ID |
| 9 | path byte length, zero for a free slot |
| 10–11 | text byte length |
| 12 | regular 0, note 1, task 2, marker 3 |
| 16–79 | absolute ASCII path |
| 80–507 | payload |
| 508–511 | IEEE CRC32 of preceding 508 bytes |

On a confirmed change, the kernel writes the alternate copy, flushes the
drive and verifies a readback before updating the in-memory view. On mount,
the newest valid generation wins. One invalid copy triggers a warning.
Unrecoverable slot damage, a broken intent sequence or a duplicate name
blocks writes. A failed write also blocks further changes until reboot.
Recovery may return an older value. There is no cross-file transaction.
CRC32 is an accidental corruption check, not authentication.

Slots 0–15 hold confirmed intents. Slots 16–59 hold ordinary text files.
Slots 60–63 are reserved for RAM-only scratch and never written by the OS.

## Export on Linux

Shut down QEMU first. For QCOW2, VDI or VMDK, convert the working disk
to a new raw file. Skip conversion for raw images.

```sh
qemu-img convert -f qcow2 -O raw mine.qcow2 copy.img
rustc --edition=2021 tools/export.rs -o /tmp/wildlight-export
/tmp/wildlight-export copy.img new-directory
```

The exporter reuses the kernel validator and requires a new output directory.
