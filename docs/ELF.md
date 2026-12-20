---
title: ELF interpreter
---
# Passage · ELF64 agent runtime

`run /agents/NAME` executes a text script in a separately linked Rust
interpreter. The kernel embeds the matching **-agent.elf** verbatim.
Both build scripts call [user/build.sh](https://github.com/elvi-systems/wildlight-os/blob/main/user/build.sh) first. No
second disk, background service or manual installation is required.

## Loading contract

On the first run with valid grants, [elf.rs](https://github.com/elvi-systems/wildlight-os/blob/main/src/elf.rs) checks the
ELF magic, little-endian ELF64 format, machine, ET_EXEC, header sizes,
single program header at offset 64, exact RX flags, alignment, addresses,
file bounds, segment size and entry range. ARM requires a full aligned
instruction at entry. The sole PT_LOAD must be fully file-backed, at most
8192 bytes. Section headers are irrelevant. There is no relocation,
dynamic linking, writable segment or BSS.

| Port | Code VA | Physical code cache | Private page VA | Return |
|---|---|---|---|---|
| x86-64 with NX | 0x402000 | 0x30000 | 0x401000 | INT 128 from Ring 3 |
| AArch64 virt | 0x80002000 | 0x40130000 | 0x80001000 | SVC 0 from EL0 |

Each platform reserves 8 KiB immediately beyond the managed arena.
It copies and zero-pads code once. A run maps those pages RX and a fresh
pool page RW/NX. IPC worker code is absent during the run. The first
argument points to this data page. On return all user mappings are revoked
and translations invalidated. The cached code stays in privileged memory.

## One invocation

| Private page offsets, inclusive | Contents |
|---|---|
| 0–427 | Script |
| 428–939 | Console grants |
| 940–1367 | Snapshot of at most one authorized file |
| 1368 | File present flag |
| 1369–1371 | Kernel-selected diagnostic, slice count and restart sentinel |
| 1408–1601 | Status, action ID and two 96-byte text fields |
| 1664–1679 | Stack overrun sentinel |
| 1680–4095 | Downward growing stack |

The [runtime](https://github.com/elvi-systems/wildlight-os/blob/main/user/runtime.rs) handles up to 16 lines and eight script
calls in one trip to user mode. Status 1 reports rejection, 2 skips and
3 requests kernel review. The kernel copies the response, releases the
page and uses its own grants to validate printable output and at most one
proposal. A persistent change still requires a separate console confirmation.
The interpreter has no direct disk access. A [one-shot timer](PREEMPT.md) bounds each run.

The trusted build supplies the native executable. The loader checks structure,
not authenticity. It cannot launch arbitrary disk binaries. Only scripts are
operator-editable. There is no general fault recovery or complete
register sanitization. The sentinel is a diagnostic. Use disposable VMs.

## Verification

Run `tools/units.sh` and, after both builds, `python3 -B tools/user.py`.
The latter checks QEMU privilege transitions and instruction addresses,
scope changes, repeated runs alongside four workers and a timer, and full
page reclamation. It boots disposable copies with the ELF permissions changed
to RWX and requires rejection without a disk change or kernel fallback.
