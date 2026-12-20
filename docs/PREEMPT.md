---
title: Preemption
---
# Pulse · User-mode preemption

The single CPU runs up to four independent invocations in round-robin
order. Try this on a fresh VM.

```text
batch show spin resume
watchdog
```

The diagnostic names select code in the bundled ELF. **spin** never
returns voluntarily. **resume** waits for two interruptions and checks a
restart sentinel so that starting from the entry point again fails.
The expected order is 1, 2, 1, 2, 1, 2, 1. The second lane completes
before the first times out. Neither diagnostic requires a disk.

For a real script, use an unused filename on a disposable volume.

```text
write /agents/test set hello
yes
append /agents/test sys 2
yes
batch show spin /agents/test resume
```

## Scheduling contract

* The kernel validates all names and reserves one private 4 KiB page per
  lane before starting any. Allocation failure rolls back the batch.
  Each invocation has its own register frame on the kernel stack.
* Only the display grant is available. Starting a batch cancels older
  pending proposals. Job deadlines are serviced between slices. The
  shell accepts its next command when the batch ends.
* On timer expiry the kernel saves user registers, revokes the mappings
  and advances to the next runnable lane. Completed lanes release their
  page immediately. No frame is restored from user-writable memory.
* The fourth user timer interrupt terminates that invocation. A normal
  run or an IPC delivery uses the same budget per handler. Both remain
  synchronous. The counters reported by **watchdog** include the final
  interrupt and accumulate until reboot.
* The nominal quantum is 50 ms. An existing earlier timer deadline can
  shorten a slice. Four interrupts are a CPU budget, not a wall-clock
  deadline. Other lanes and console output also take time.

## Hardware and limits

x86-64 uses PIT IRQ0, a Ring 3 interrupt frame, general registers and
FXSAVE/FXRSTOR. AArch64 uses the physical timer, GICv2 and the lower-EL
IRQ vector. It saves x0–x30, SP_EL0, ELR_EL1 and SPSR_EL1 for the
soft-float target. The console interrupts are masked during user slices.
No periodic timer runs for idle workers. The processor returns to HLT or
WFI when no timed work remains.

The watchdog relies on the guest timer and a functioning kernel. It
cannot reset the board or recover from a kernel hang. Only the bundled
interpreter and built-in workers execute native code. The kernel remains
non-preemptible. No hard real-time guarantee is provided.

## Verification

After building both ports, run **python3 -B tools/preempt.py**. The test
checks user-mode timer IRQs in QEMU traces, output order, timer job progress,
independent timeouts, failed batch rollback, permission denial, IPC reuse,
page reclamation and a five-second idle window. It uses private disk copies.
