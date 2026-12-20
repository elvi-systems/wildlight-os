## Daybreak · ARM64

Wildlight now boots directly from ELF or BIN on AArch64 QEMU virt.
The flat kernel is 35,760 bytes on ARM64 and 35,840 bytes on x86-64.
Both use the same filesystem, agent permissions and scheduler.

* Tested with 16 MiB of guest RAM. Both ARM images and all five x86 boot formats passed.
* 21 unit tests passed. Verified cold restart, permission denial, cancellation, read-only fallback and shared data across ARM → x86 → ARM.
* No timer interrupts in five idle seconds on either architecture. Power draw on physical hardware remains unmeasured.

Use a copy of data.img with modern VirtIO on ARM or IDE with the x86 ISO.
Storage is plaintext. This release targets virtual machines. It does not
boot on Android phones or provide hardware isolation for agents.

[Boot instructions](https://github.com/Nec0ti/wildlight-os/blob/v0.0.5/README.md) · [Türkçe](https://github.com/Nec0ti/wildlight-os/blob/v0.0.5/docs/TR.md)
