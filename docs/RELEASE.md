## Pulse · Preemptive multitasking and watchdog

Up to four user-mode agents share a single CPU. The one-shot timer interrupts
running code, saves its registers and rotates to the next ready lane. On
the fourth interruption the watchdog stops that invocation.

```text
batch show spin resume
watchdog
```

The second lane resumes and finishes while the first is stuck. Replace
the diagnostic names with script paths for display-only batches.
Single runs and IPC handlers also receive a watchdog budget. The kernel
remains non-preemptible. This watchdog cannot reset a stalled board.

| Flat kernel | 0.0.7 | 0.0.8 |
|---|---:|---:|
| x86-64 | 47,560 B | 51,128 B |
| ARM64 | 50,360 B | 54,544 B |

33 unit tests and all seven boot formats passed. QEMU traces confirmed
timer interrupts in user mode on x86-64, Cortex-A53 and Cortex-A72.
All three recorded zero timer interrupts in five idle seconds after
the test. Physical power consumption remains unmeasured.

[Scheduling guide](https://github.com/Nec0ti/wildlight-os/blob/v0.0.8/docs/PREEMPT.md) · [Türkçe](https://github.com/Nec0ti/wildlight-os/blob/v0.0.8/docs/TR.md)
