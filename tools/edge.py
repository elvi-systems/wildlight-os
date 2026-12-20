"""Trusted bridge smoke test under a hard 2 MiB guest RAM budget."""
import json, time, re
from pathlib import Path
from tempfile import TemporaryDirectory
from persistence import boot,base,save
from arm import arm,prefix

def invoke(run,ident,name,grants,payload=''):
    line=f'invoke {ident} {name} {grants}|{payload}'
    if not line.isascii() or not line.isprintable() or len(line)>512:
        raise ValueError('invalid serial request')
    reply=run(line,'{"v":1,')
    if isinstance(reply,bytes):
        reply=reply.decode()
    [frame]=[json.loads(x) for x in reply.splitlines() if x.startswith('{"v":')]
    assert frame['v']==1 and frame['id']==ident
    return frame

def check(cpu):
    x=cpu=='x86_64'
    device='virtio-net-pci,disable-modern=on,romfile=' if x else 'virtio-net-device'
    net=['-netdev','user,id=n,restrict=on','-device',device+',netdev=n']
    with TemporaryDirectory() as tmp:
        disk=Path(tmp)/'work.img'
        disk.write_bytes(Path(base+'.img' if x else prefix+'-data.img').read_bytes())
        def start():
            return boot(disk,'raw',extra=net,ram=2) if x else arm(disk,cpu=cpu,extra=net,ram=2)
        with start() as (r,_):
            r('mem','9/15')
            assert invoke(r,1,'bookmark','mark')['status']=='not_installed'
            for name in ('status','urgent','bookmark'):
                save(r,'module install '+name)
        with start() as (r,_):
            r('net on','VirtIO')
            r('dhcp','Queued')
            time.sleep(.2)
            r('socket','bound ip=')
            assert invoke(r,2,'bookmark','mark')['action']=='mark'
            assert invoke(r,3,'status','show')['status']=='denied'
            assert invoke(r,4,'status','read=/tmp/status show','a'*97)['status']=='input'
            scope='read=/tmp/inbox task'
            assert invoke(r,5,'urgent',scope,'quiet')['status']=='skip'
            for i in range(4):
                r('spawn echo','Spawned')
            r('after 60000 test','Queued')
            for i in range(100):
                payload=f'URGENT "{i}" | \\ yes'
                f=invoke(r,6+i,'urgent',scope,payload)
                assert f==dict(v=1,id=i+6,status='ok',text=payload,action='task',output=''),f
            r('yes','Nothing pending')
            r('mem','peak 15')
            r('kill 1','Stopped')
            for i in range(1,5):
                r(f'stop {i}','Stopped')
            r('mem','9/15')
            def ticks():
                return re.search('timer=([0-9]+)',str(r('idle','tickless')))[1]
            before=ticks()
            time.sleep(5)
            assert before==ticks()
            print(cpu,'2 MiB persistent modules + 100 invokes, 4 IPC workers, timer, NIC, idle delta=0 PASS',flush=True)
if __name__=='__main__':
    for cpu in ('x86_64','cortex-a53','cortex-a72'):
        check(cpu)
