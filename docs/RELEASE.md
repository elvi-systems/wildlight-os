## Signal · VirtIO network and IPv4

Network support is opt-in. Use **net on** to start the TCP echo service,
**net** to inspect counters and **net off** to reset the adapter. The
[local QEMU guide](https://github.com/Nec0ti/wildlight-os/blob/v0.0.9/docs/NETWORK.md)
includes both guest commands and a Python client.

| Target | Flat kernel | Network DMA including rings |
|---|---:|---:|
| x86-64 legacy PCI | 57,080 B | 36 KiB |
| ARM64 modern MMIO | 60,688 B | 12.5 KiB |

38 unit tests and seven boot formats passed. The loopback tests echoed
149,013 bytes per CPU model on x86-64, Cortex-A53 and Cortex-A72.
RX, TX, network IRQ and timer counts stayed unchanged over five idle
seconds on each. Physical power consumption is unmeasured.

The experimental stack serves a single plaintext TCP connection and
answers ARP and ICMP echo requests. Use isolated VMs only. There is
no general socket API or network access for agents. FS v1 is unchanged.

[Türkçe](https://github.com/Nec0ti/wildlight-os/blob/v0.0.9/docs/TR.md)
