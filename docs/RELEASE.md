## Passage · User-mode agents

Agent scripts now execute through a Rust ELF64 interpreter in x86 Ring 3
and ARM EL0. Existing commands and FS v1 volumes remain compatible.
The kernel checks returned requests before presenting a confirmation.

| Target | Boot kernel including interpreter | Embedded agent ELF |
|---|---:|---:|
| x86-64 | 47,560 B | 6,048 B |
| AArch64 | 50,360 B | 6,320 B |

Code loads once into an 8 KiB reserved cache. Each invocation borrows one
4 KiB page. No periodic task is added. All three emulated CPUs recorded
zero timer interrupts during five idle seconds. Physical power is unmeasured.

31 unit tests and seven boot formats passed. QEMU traces confirmed user-mode
returns on x86-64, Cortex-A53 and Cortex-A72. All rejected an altered RWX
segment and kept the disk unchanged.

Boot the usual images. The two **-agent.elf** files are inspection copies.
Only the bundled runtime is loaded. User-supplied native binaries and
preemption remain outside this release.

[ELF guide](https://github.com/Nec0ti/wildlight-os/blob/v0.0.7/docs/ELF.md) · [Türkçe](https://github.com/Nec0ti/wildlight-os/blob/v0.0.7/docs/TR.md)
