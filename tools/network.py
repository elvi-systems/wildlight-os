"""Loopback-only QEMU SLIRP. Test with persistent storage and the watchdog live."""
from arm import arm,prefix
from persistence import boot,base,save
from pathlib import Path
from tempfile import TemporaryDirectory
import socket,time,re


def transfer(port,payload):
    with socket.create_connection(('127.0.0.1',port),timeout=6) as conn:
        conn.sendall(payload)
        buf=bytearray()
        while len(buf)<len(payload):
            chunk=conn.recv(16384)
            assert chunk, len(buf)
            buf.extend(chunk)
        assert buf==payload
        conn.shutdown(socket.SHUT_WR)
        assert conn.recv(1)==b''


def check(run,port):
    run('net','Network off')
    run('net on','VirtIO 10.0.2.15')
    run('net on','VirtIO 10.0.2.15')
    run('net','listen')
    save(run,'write /tmp/check echo')
    run('batch show spin resume','watchdog stopped')
    total=0
    for n in [1,511,512,513,16384,131072]:
        transfer(port,bytes(i%251 for i in range(n)))
        total+=n
        time.sleep(.08)
        s=run('net','listen')
        assert f'echo={total} ' in s,s
    run('cat /tmp/check','echo')
    run('audit','Queued 1')
    transfer(port,b'both queues')
    time.sleep(1.45)
    run('jobs','audit OK')
    def idle():
        status=run('net','listen')
        counts=[int(i) for i in re.findall(r'(?:rx|tx|irq)=(\d+)',status)]
        assert len(counts)==3 and min(counts)>0,status
        timer=int(re.search(r'timer=(\d+)',run('idle','tickless'))[1])
        return counts+[timer]
    before=idle()
    time.sleep(5)
    assert idle()==before
    run('net off','Network off')
    run('net on','VirtIO 10.0.2.15')
    transfer(port,b'restarted')
    run('net off','Network off')
    run('mem','10/16')
    print(total+20,'bytes, reconnect, disk, idle delta=0',before,flush=True)


with TemporaryDirectory() as tmp:
    for cpu in ('x86_64','cortex-a53','cortex-a72'):
        print(cpu,flush=True)
        x=cpu=='x86_64'
        disk=Path(tmp)/'disk'
        disk.write_bytes(Path(base+'.img' if x else prefix+'-data.img').read_bytes())
        original=disk.read_bytes()
        with socket.socket() as reservation:
            reservation.bind(('127.0.0.1',0))
            port=reservation.getsockname()[1]
        device='virtio-net-pci,disable-modern=on,romfile=' if x else 'virtio-net-device'
        extra=['-netdev',f'user,id=priv,restrict=on,hostfwd=tcp:127.0.0.1:{port}-:8080',
               '-device',device+',netdev=priv']
        with (boot(disk,'raw',extra=extra) if x else arm(disk,cpu=cpu,extra=extra)) as (cmd,banner):
            check((lambda s,e:cmd(s,e).decode()) if x else cmd,port)
        assert disk.read_bytes()==original
        with (boot(disk,'raw') if x else arm(disk,cpu=cpu)) as (cmd,banner):
            cmd('net on','No compatible VirtIO NIC')
            cmd('idle','tickless')
