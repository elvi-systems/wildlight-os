## Stillness · Managed memory and cooperative scheduling

Wildlight now sleeps between input interrupts when there is no scheduled work.
QEMU delivered **0 vs 200 timer interrupts** over five idle seconds compared
with v0.0.2. This is a VM measurement, not a battery benchmark.

* 30,360 byte flat Rust kernel. Sixteen 4 KiB managed pages.
* One optional shared queue page for 16 jobs. Try **after 500 hello**,
  **every 2000 ping**, **jobs**, **kill 2**, **mem** and **idle**.
* **audit** checks the mounted data slots in cooperative slices.
* 15 unit tests and five QEMU boot formats passed. Existing v1 data works.

Use the **QCOW2** for a new VM. For existing data, boot the **ISO** with
a backup copy of your v0.0.2 disk as primary IDE master. ISO alone runs
in RAM. The blank data.img is not bootable. Do not overwrite your files.

x86-64 BIOS only. Jobs are volatile and timing is approximate. No ARM
or Android support, isolation, encryption or model inference.

[Results](https://github.com/Nec0ti/wildlight-os/blob/v0.0.3/docs/RUNTIME.md) · [Türkçe](https://github.com/Nec0ti/wildlight-os/blob/v0.0.3/docs/TR.md) · [Boot guide](https://github.com/Nec0ti/wildlight-os/blob/v0.0.3/README.md)
