---
title: Process messages
---
# Relay · synchronous IPC

The operator creates up to four resident workers with `spawn echo` or
`spawn upper`. Each gets a monotonically increasing PID and a zeroed
4 KiB private page. State persists between calls until stop, fault or reboot.
Each delivery restarts the fixed handler at its entry point. The first
96 bytes carry printable ASCII. The next four hold a little-endian message
counter. No user pointers cross the boundary.

| Command | Effect |
|---|---|
| ps | List PIDs and outgoing endpoints. Zero means disconnected. |
| link A B | Replace A's route only after validating B and rejecting cycles. |
| unlink A | Clear the route. |
| send A TEXT | Deliver 1–96 bytes, synchronously forwarding each result. |
| stop A | Remove incoming links, drop A's route and release its page. |

Only the trusted console selects destinations and sees all outputs.
The kernel copies the length-bounded result between address spaces and
checks the output before forwarding it. Earlier hops retain their counters
if a later one faults. The [watchdog](PREEMPT.md) covers each active handler. Idle workers need no timer. Routes are volatile and a delivery runs at most four handlers.

## Execution boundary

One CPU switches the private page mapping at a fixed virtual address.
The code page is shared, read-only and executable. The private page is
writable and non-executable. The kernel revokes its user mapping and
invalidates translations on return. The privileged identity map remains
supervisor-only. Stackless workers cannot choose a syscall or destination.
They return through INT 128 or SVC 0. The timer can interrupt user execution. The page pool uses 9 of 15 pages before spawning,
13 with four workers and 14 with the scheduler active too.

| Port | User code | User data | Additional fixed storage outside the pool |
|---|---|---|---|
| x86-64 with NX | 0x400000 | 0x401000 | GDT/TSS at 0x6000, table at 0x9000, code at 0xa000 |
| ARM64 virt | 0x80000000 | 0x80001000 | Tables at 0x40102000 and 0x40103000, code at 0x40104000 |

Only bundled handlers are supported. There is no arbitrary executable
loader, general exception recovery, or guarantee
against side channels. Agent ABI 1 scripts use a separate [user ELF](ELF.md). Do not use sensitive data.

## Verification

Run `python3 -B tools/ipc.py` after both builds. It checks QEMU 11.1.2
exception traces as well as console output. The diagnostic workers
`probe`, `readonly` and `foreign` exercise kernel read protection, code
write protection and supervisor alias protection for the first worker's
page in the test layout. Expected faults remove the offending PID.
The suite checks route cleanup, PID freshness, independent counters,
page reclamation, timer operation and an unchanged disk on x86-64,
Cortex-A53 and Cortex-A72. Trace formatting can differ across QEMU versions.
