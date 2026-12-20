"""Guest UDP round trip to host, SLIRP DORA, private Ethernet DNS responder."""
import socket,time,struct,re
from arm import arm
from persistence import boot,base

def port():
    with socket.socket(type=socket.SOCK_DGRAM) as s:
        s.bind(('127.0.0.1',0))
        return s.getsockname()[1]

def machine(cpu,net):
    x=cpu=='x86_64'
    device='virtio-net-pci,disable-modern=on,romfile=' if x else 'virtio-net-device'
    extra=['-netdev',net+',id=n','-device',device+',netdev=n','-snapshot']
    return boot(base+'.img','raw',extra=extra) if x else arm(cpu=cpu,extra=extra+['-global','virtio-mmio.force-legacy=false'])

def dns(s,run):
    run('dns edge.test','Queued')
    arp,remote=s.recvfrom(2000)
    server=bytes.fromhex('024455667788')
    guest=arp[6:12]
    assert arp[12:14]==b'\x08\x06'
    s.sendto(guest+server+arp[12:21]+b'\x02'+server+arp[38:42]+arp[22:32]+bytes(18),remote)
    query=s.recv(2000)
    assert query[54:]==b'\x04edge\x04test\x00\x00\x01\x00\x01'
    data=query[42:44]+bytes.fromhex('81800001000100000000')+query[54:]+bytes.fromhex('c00c000100010000003c0004c0000207')
    ip=bytearray(query[14:34])
    ip[12:20]=ip[16:20]+ip[12:16]
    ip[2:4]=struct.pack('!H',28+len(data))
    ip[10:12]=bytes(2)
    c=sum(struct.unpack('!10H',ip))
    while c>65535:
        c=(c&65535)+(c>>16)
    ip[10:12]=struct.pack('!H',65535-c)
    packet=guest+server+query[12:14]+ip+query[36:38]+query[34:36]+struct.pack('!HH',8+len(data),0)+data
    s.sendto(packet[:42]+bytes(2)+packet[44:],remote)
    time.sleep(.08)
    run('socket','query ip=')
    s.sendto(packet,remote)
    time.sleep(.08)
    run('socket','answer=192.0.2.7')
    run('idle','tickless')

for cpu in ('x86_64','cortex-a53','cortex-a72'):
    p=port()
    with machine(cpu,f'user,dhcpstart=10.0.2.17,hostfwd=udp:127.0.0.1:{p}-10.0.2.17:9000') as (r,_):
        r('net on','VirtIO')
        r('dhcp','Queued')
        time.sleep(.2)
        r('socket','bound ip=10.0.2.17 dns=10.0.2.3')
        r('socket bind 9000','Bound')
        with socket.socket(type=socket.SOCK_DGRAM) as s:
            s.settimeout(3)
            s.sendto(b'hello',('127.0.0.1',p))
            time.sleep(.15)
            r('socket recv',f'10.0.2.2:{s.getsockname()[1]} 68656c6c6f')
            r(f'socket send 10.0.2.2 {s.getsockname()[1]} pong','Queued')
            assert s.recv(100)==b'pong'
        r('idle','tickless')
        r('socket close','Closed')
    with socket.socket(type=socket.SOCK_DGRAM) as s:
        s.bind(('127.0.0.1',0))
        s.settimeout(3)
        with machine(cpu,f'socket,udp=127.0.0.1:{s.getsockname()[1]},localaddr=127.0.0.1:{port()}') as (r,_):
            r('net on','VirtIO')
            dns(s,r)
    print(cpu,'DORA, UDP, DNS and tickless PASS')
