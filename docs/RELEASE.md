## Beacon

A bounded UDP socket, DHCPv4 acquisition and single-question DNS A lookups
for the trusted controller on isolated /24 links. Network off at boot.
[Commands and restrictions](https://github.com/Nec0ti/wildlight-os/blob/v0.0.10/docs/NETWORK.md).
No automatic lease expiry or renewal, Internet routing, or agent network grants.

40 host tests and QEMU regression suites including a changed DHCP address,
UDP round trip, mismatched DNS ID rejection, correct DNS answer and idle
checks on x86-64, Cortex-A53 and A72. Flat binaries 67,216 and 68,880 bytes
respectively for x86-64 and ARM64. FS v1 retained. Use copies of existing data.
