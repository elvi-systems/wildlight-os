## Relay · Process isolation and IPC

Built-in workers run in x86-64 Ring 3 and ARM64 EL0. Each uses one
private 4 KiB data page and shares a read-only executable page.
Four workers can stay resident. Delivery is synchronous, with a
96-byte limit and no periodic wake-up.

```text
spawn echo
spawn upper
link 1 2
send 1 hello
```

The second worker prints HELLO. Inspect routes with `ps`.

| Flat image | 0.0.5 | 0.0.6 |
|---|---:|---:|
| x86-64 | 35,840 B | 41,288 B |
| ARM64 | 35,760 B | 42,168 B |

24 unit tests passed. QEMU traces confirmed access faults on x86-64,
Cortex-A53 and Cortex-A72. All seven boot formats passed. Four idle
workers produced zero timer interrupts in five seconds on each CPU.
Physical power draw remains unmeasured.

Only built-in workers use hardware isolation. Agent scripts still run in
the kernel interpreter. No arbitrary native binaries or preemptive processes.
FS v1 is unchanged. Back up your data volume before booting.

[IPC details](https://github.com/Nec0ti/wildlight-os/blob/v0.0.6/docs/IPC.md) · [Türkçe](https://github.com/Nec0ti/wildlight-os/blob/v0.0.6/docs/TR.md)
