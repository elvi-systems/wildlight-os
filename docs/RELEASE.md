## Threshold · Agent ABI v1

Five interpreted system calls, explicit per-run permissions and a single
confirmation step for persistent actions. Try **run /agents/demo** to see
a denial. Then **run /agents/demo task**, **yes**, **ls**.

* 36,280 byte kernel. No new managed page during the keyboard demo.
* 16 instructions and 8 calls per run. At most one read scope, one display
  line and one pending proposal.
* 21 unit tests and five boot formats passed in QEMU. Verified byte-identical
  disks after denied and cancelled runs, persistence of confirmed actions,
  scheduler behavior and zero timer interrupts over five idle seconds.

Legacy x86-64 BIOS. Use a working QCOW2 copy or pair the ISO with an IDE
data disk. Back up existing volumes. The interpreter does not provide
hardware process isolation. No AI inference, native agents or encrypted storage.

[Agent guide](https://github.com/Nec0ti/wildlight-os/blob/v0.0.4/docs/AGENTS.md) · [Türkçe](https://github.com/Nec0ti/wildlight-os/blob/v0.0.4/docs/TR.md) · [Boot guide](https://github.com/Nec0ti/wildlight-os/blob/v0.0.4/README.md)
