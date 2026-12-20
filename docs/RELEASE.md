## Waypoint

First agent integration milestone for private QEMU labs. A trusted serial
controller sends a bounded event to an installed user-mode skill and gets
a JSON v1 response. No implicit writes or model inference.

[First boot](https://elvi-systems.github.io/wildlight-os/BOOT.html) ·
[API](https://elvi-systems.github.io/wildlight-os/API.html) ·
[Modules](https://github.com/elvi-systems/wildlight-modules)

* Managed baseline 36 KiB, down from 40 KiB. Pool 60 KiB, six spare pages.
* Flat images 73,168 B x86-64 and 77,072 B ARM64. FS v1 and ABI v1 retained.
* 40 host tests and 13 guest suites. QEMU x86-64, A53 and A72 each handled
  100 requests with 2 MiB, four workers, scheduler, storage and NIC.
* Zero extra timer interrupts in five idle seconds on each target.

Experimental VM scope. No physical power measurements or hardware certification.
Use synthetic data and isolated links. DHCP requires manual session limits.
