---
title: VirtIO networking
---
# Signal · VirtIO networking

Use one VM at a time with the commands below. They forward only host
loopback port 18080 to guest TCP 8080. Use a disposable test network.
There is no authentication, encryption or protection against traffic floods.
Do not expose the guest to a LAN or the internet.

## Start one guest

x86-64, legacy BIOS, PCI I/O with INTx. The snapshot discards guest writes.

```sh
qemu-system-x86_64 -m 16 -nographic \
  -drive file=wildlight-0.1.0-x86_64.img,format=raw,if=ide,snapshot=on \
  -netdev user,id=n,restrict=on,hostfwd=tcp:127.0.0.1:18080-:8080 \
  -device virtio-net-pci,disable-modern=on,romfile=,netdev=n
```

ARM64, QEMU virt, GICv2, modern MMIO. This example runs in RAM.

```sh
qemu-system-aarch64 -M virt,gic-version=2 -cpu cortex-a53 -m 16 -nographic \
  -kernel wildlight-0.1.0-aarch64.elf -global virtio-mmio.force-legacy=false \
  -netdev user,id=n,restrict=on,hostfwd=tcp:127.0.0.1:18080-:8080 \
  -device virtio-net-device,netdev=n
```

Type **net on** in Wildlight. In a separate host terminal run this test.

```sh
python3 - <<'PY'
import socket
data = b"hello Wildlight"
with socket.create_connection(("127.0.0.1", 18080), timeout=5) as client:
    client.sendall(data)
    received = client.makefile("rb").read(len(data))
    assert received == data
    print(received)
PY
```

Type **net** in the guest to inspect counters. **net off** resets the NIC,
drops any session and clears packet counters. IRQ counts are cumulative
since boot. **idle** shows timer activity. Ctrl+A followed by X exits QEMU.

## Implementation and limits

* One interface, static 10.0.2.15, ARP replies, unfragmented IPv4 with a
  20-byte header, ICMP echo replies and a passive TCP echo service.
* One peer and one unacknowledged outbound segment. A 512-byte receive
  window bounds buffering. The guest verifies checksums and tracks
  sequence numbers, duplicate segments, FIN and RST. It retries outstanding
  data up to three times with exponential backoff and expires inactive
  established sessions after about ten seconds.
* This is an experimental subset. It lacks outbound TCP connect,
  TLS, general TCP congestion control and full close handling.
  Sequence numbers are deterministic. The echo endpoint has no path to
  the shell, task store or user-mode agents.
* Four RX and four TX buffers of 1536 bytes each. DMA including rings uses
  36 KiB on PCI or 12.5 KiB on MMIO, outside the managed pool. PCI needs
  bus 0 function 0, a BIOS-assigned I/O BAR, dedicated IRQ 9–11 and queues
  of at most 256 entries. MMIO negotiates up to eight entries per queue.
* RX interrupts wake a sleeping CPU. The main loop handles at most four
  buffers per pass. TX completion interrupts are suppressed. The 50 ms
  timer runs during a TCP session and parks after close when no other work
  needs it. A listening endpoint alone requires no timer.

## Reproduction

Run `tools/units.sh` for protocol cases and `python3 -B tools/network.py`
after building both ports. The latter uses an ephemeral host port per VM,
compares binary replies across eight connections, checks disk integrity,
exercises watchdog and disk audit, disables and reopens the NIC, and checks
the missing-device path. It verifies stable RX, TX, NIC IRQ and timer
counters across five seconds with the listener enabled and no client.
These counts are guest observations, not physical power measurements.

## Datagrams

The trusted controller can use one nonblocking UDP socket on the local /24.
The network starts at 10.0.2.15. Use a private emulator link only.

```text
net on
dhcp
socket
socket bind 9000
socket send 10.0.2.2 9001 ping
socket recv
socket close
net off
```

Wait for bound before binding. DHCP performs discover, offer, request and ACK
with a directly attached server. The lease field reports seconds offered.
This short-session lab client has no automatic expiry or renewal. Disconnect
before expiry. No router or relays. Close the UDP socket and finish TCP
before requesting another address. The previous configuration survives failure.

Bind accepts 1024–65535 except 53123. Send takes up to 256 printable ASCII
bytes including spaces. Recv consumes one binary datagram as IP:port and hex,
or returns Empty. Oversize and additional pending packets are dropped.
Sent means submitted locally, with no delivery guarantee. Control operations
time out after 80 ticks. Retry explicitly. No timer for a bound idle socket.

Use `dns edge.test` then `socket` to inspect the result. Only trust answer
when state is resolved. Supports one IN A question and a direct first
A answer with a compressed owner pointing at the question. No cache or CNAME.
Restricted SLIRP can omit DNS and block sends. Run `python3 -B tools/udp.py`
from the built checkout for a self-contained local responder and round trip.
