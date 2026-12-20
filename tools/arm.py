"""Exercise the ELF and flat kernel in QEMU virt and share a v1 disk with x86."""
from contextlib import contextmanager
from pathlib import Path
from tempfile import TemporaryDirectory
from shutil import copyfile
from persistence import boot,save
import os,select,subprocess,time,re

prefix="dist/wildlight-0.1.0"
@contextmanager
def arm(disk=None,ext="elf",cpu="cortex-a53",readonly=False,trace=None,kernel=None,extra=(),ram=16):
    options=['qemu-system-aarch64','-machine','virt,gic-version=2','-cpu',cpu,
             '-m',str(ram),'-smp','1','-no-reboot','-display','none',*(extra or ['-nic','none']),
             '-monitor','none','-serial','stdio','-kernel',kernel or prefix+'-aarch64.'+ext]
    if disk:
        options+=['-global','virtio-mmio.force-legacy=false','-drive',
                  f'file={disk},if=none,format=raw,id=wl,readonly={"on" if readonly else "off"}','-device','virtio-blk-device,drive=wl']
    if trace:
        options+=['-d','int','-D',str(trace)]
    p=subprocess.Popen(options,stdin=subprocess.PIPE,stdout=subprocess.PIPE)
    def cmd(line,expected=''):
        if line:
            p.stdin.write(line.encode()+b'\r')
            p.stdin.flush()
        reply=b''
        limit=time.monotonic()+6
        while not reply.endswith(b'wl> ') or (line and line.encode()+b'\r\n' not in reply):
            assert select.select([p.stdout],[],[],max(0,limit-time.monotonic()))[0],(line,reply)
            block=os.read(p.stdout.fileno(),8192)
            assert block,(line,reply)
            reply+=block
        text=reply.decode()
        assert expected in text,(line,expected,text)
        return text
    try:
        yield cmd,cmd('','0.1.0')
    finally:
        p.kill()
        p.wait()

def timer(run):
    return int(re.search('timer=([0-9]+)',run('idle','tickless'))[1])

if __name__=='__main__':
    for ext in ['bin','elf']:
        with arm(ext=ext) as (run,banner):
            assert 'RAM only' in banner
            run('info','ARM64')
            run('run /agents/demo','permission denied')
            run('yes','Nothing pending')
            run('run /agents/demo task','yes/cancel')
            run('cancel','Cancelled')
            run('mem','9/15')
            run('after 150 hello','Queued 1')
            time.sleep(.45)
            run('jobs','[job 1] hello')
            run('every 150 pulse','Queued 2')
            time.sleep(.65)
            log=run('kill 2','Stopped 2')
            assert log.count('[job 2] pulse')>=2,log
            run('mem','9/15')
            before=timer(run)
            time.sleep(5)
            assert timer(run)==before
            print(ext,'RAM, permissions, scheduler, reclamation, idle timer delta=0 over 5s PASS',flush=True)
    with TemporaryDirectory() as tmp:
        d=Path(tmp)/'shared.img'
        copyfile(prefix+'-data.img',d)
        initial=d.read_bytes()
        with arm(d,readonly=True) as (run,banner):
            assert 'RAM only' in banner
            save(run,'note volatile')
        with arm(d) as (run,banner):
            assert 'VirtIO persistent' in banner
            run('run /agents/demo','permission denied')
            run('run /agents/demo task','yes/cancel')
            run('cancel','Cancelled')
        assert d.read_bytes()==initial
        print('read-only fallback, denial and cancellation unchanged PASS')
        with arm(d) as (run,banner):
            assert 'VirtIO persistent' in banner,banner
            save(run,'write /user/identity.md elvi')
            save(run,'run /agents/demo task')
            run('audit','Queued 1')
            time.sleep(1.45)
            run('jobs','audit OK')
        with arm(d,'bin') as (run,banner):
            run('ls','1 Task measure idle current')
            run('cat /user/identity.md','elvi')
            save(run,'note arm64')
        with boot(d,'raw',True) as (run,banner):
            run('ls','2 Note arm64')
            save(run,'note x86')
        with arm(d,cpu='cortex-a72') as (run,banner):
            run('ls','3 Note x86')
            run('cat /user/identity.md','elvi')
        print('ARM64 cold boot, audit and ARM -> x86 -> ARM PASS',flush=True)
        unrelated=b'?'*1474560
        d.write_bytes(unrelated)
        with arm(d) as (run,banner):
            assert 'RAM only' in banner
            save(run,'note volatile')
        assert d.read_bytes()==unrelated
        print('unrelated disk unchanged PASS')
