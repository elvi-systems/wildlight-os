---
title: System requirements
---
# System requirements

The smallest tested agent profile uses 2 MiB of guest RAM and one virtual CPU. The host needs additional memory for QEMU. Use 16 MiB for the full regression suite and the ISO examples.

| Target | CPU and devices | Flat kernel | Boot ELF |
|---|---|---:|---:|
| x86-64 | BIOS, NX, serial, IDE | 73,168 B | 77,688 B |
| ARM64 | virt, EL1, GICv2, PL011, A53 or A72 | 77,072 B | 81,600 B |

## Memory budget

The 15-page pool reserves 60 KiB. Files and intents share 9 pages (36 KiB). Four workers, a scheduler and a running invocation take the six remaining pages. A failed allocation rejects the request. The pool excludes the kernel, stack, page tables, interpreter code and device DMA. Disk images include boot and storage padding. The optional FS disk is 1,474,560 bytes.

## Power and load

The test reboots after module installation, obtains DHCP, spawns four IPC workers, schedules one job and issues 100 events on each target. After cleanup the pool returns to 9 pages. Five idle seconds produced zero additional timer interrupts on each VM with the NIC attached. Active transfers, queued jobs and device interrupts can still wake a CPU.

These are QEMU observations. Power, battery life, real-time deadlines and physical board support are unverified. No embedded language model, Android hypervisor or microphone driver is included.
