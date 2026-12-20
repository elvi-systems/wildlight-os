## Afterglow · Wildlight FS v1

Store confirmed notes, tasks, markers and editable profiles across restarts.
Try **tree**, **write /user/identity.md elvi**, **yes**, then reboot and
run **cat /user/identity.md**.

**Recommended** · Download the QCOW2 and boot a working copy on primary IDE.
ISO boot requires the separate **data.img** for persistence. ISO alone uses
RAM. The data volume is not bootable. Keep a backup and avoid personal data.

All five boot formats passed QEMU 11.1.2 tests with 16 MiB RAM, including
process termination and restart. Tested volatile scratch, cancellation,
single-copy recovery, double-copy failure and unrelated disk preservation.
Seven Rust unit tests, PS/2 input and offline export also passed.

Legacy x86-64 BIOS only. Plaintext, fixed directories, 16 intent slots,
44 persistent text slots and four volatile scratch files. No AI model yet.

[Guide](https://github.com/Nec0ti/wildlight-os/blob/v0.0.2/README.md) · [Türkçe](https://github.com/Nec0ti/wildlight-os/blob/v0.0.2/docs/TR.md) · [Disk format](https://github.com/Nec0ti/wildlight-os/blob/v0.0.2/docs/FS.md)
