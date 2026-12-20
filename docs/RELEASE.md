## Satchel

Offline module manager with three reviewed skills, explicit grants and
conflict detection. Try `module list`, then
[run the inbox example](https://github.com/Nec0ti/wildlight-os/blob/v0.0.11/docs/MODULES.md).
The [official registry](https://github.com/Nec0ti/wildlight-modules)
accepts manual PR review. ABI 1 and FS 1 remain compatible.

ARM64 block requests use a one-second counter deadline under host contention.
Test coverage includes 40 host tests, disk reboot, denied grants, conflict
preservation, IPC, scheduling, watchdog and network checks on QEMU x86-64,
Cortex-A53 and A72. Experimental. Keep private data out of the guest.
