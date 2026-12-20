---
title: Memory and jobs
---
# Memory and scheduling

## Managed memory

[pages.rs](https://github.com/elvi-systems/wildlight-os/blob/main/src/pages.rs) owns a page-aligned 60 KiB arena at physical
0x32000..0x41000 on x86, between the boot payload and the stack. A linker assertion
guards the lower boundary. First-fit allocation uses a 16-bit bitmap.
Typed handles release contiguous 4 KiB pages on drop. There is no general
heap, physical RAM discovery or secure wiping.

In the release build, the Wildlight FS cache and intent store hold 9 pages
combined. The first runtime job reserves one extra page. All 16 jobs share
that page. It is returned after the last completion or cancellation. The
pool counters exclude code, stack, boot tables and devices.

## Cooperative dispatch

[Scheduler](https://github.com/elvi-systems/wildlight-os/blob/main/src/scheduler.rs) uses a fixed array ordered at dispatch by
deadline then ID. Jobs are bounded kernel operations, not processes or threads.
The disk audit yields after four of the 60 nonvolatile slots. It checks the
active copy against the mounted image and never repairs or writes sectors.
It is not an atomic snapshot or a check of both copies.

The primary PIC enables PS/2 and UART input. With no scheduled work, IRQ0 is
masked. STI followed by HLT sleeps between inputs. When jobs exist, the PIT
is rearmed in one-shot mode in 50 ms increments, including for long waits.
Requested delays are 50 to 3,600,000 ms, rounded up. A job joining a running
interval waits one extra tick. Timings are approximate. Long console output,
disk I/O or a paused VM can delay work. No wall-clock deadline guarantee.

## Reproducing the comparison

Run **python3 tools/runtime.py --compare** with both releases' original
x86_64.img files under dist. QEMU 11.1.2 TCG, one vCPU, 16 MiB, IDE snapshot,
serial console, no display. The script waits 300 ms after the prompt then
counts delivered hardware INT 0x20 events in QEMU's interrupt trace.

| Version | Idle window | Timer IRQs | Flat kernel bytes |
|---|---:|---:|---:|
| 0.0.2 | 5.002 s | 200 | 24,128 |
| 0.0.3 | 5.000 s | 0 | 30,360 |

This measures guest timer interrupts only. It does not quantify watts,
battery life, host scheduling or all physical CPU wakeups.

Validation also covered 15 unit tests, live scheduler saturation and reuse,
PS/2 and serial input, five boot formats, cold restarts, damaged sectors,
unrelated disk preservation and read/write of an existing 0.0.2 data image.

## 0.0.4 · Threshold

The flat kernel grew from 30,360 to 36,280 bytes. The demo shared the existing
file store and used no additional managed pages. Peak managed usage during
the PS/2 demo was 10/16 pages. Stack memory is separate. The interpreter
runs synchronously on request and creates no polling job.

At v0.0.4, **tools/runtime.py --compare** compares 0.0.3 and 0.0.4 raw
images in dist. Both registered zero idle timer IRQs (5.000 s and 5.001 s).
This is an emulator observation only. The previous 0.0.2 comparison is
reproducible with the script at tag v0.0.3.

## 0.0.6 · Relay

[Isolated workers](IPC.md) draw pages from the same pool on demand.
With four resident workers and no timed job, each tested CPU model
registered zero timer interrupts in a five-second window in QEMU.
The x86 trace comparison against 0.0.5 also recorded zero in both
versions. No physical power measurement was performed.
