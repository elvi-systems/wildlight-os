"""Cold boots on disposable copies. Kill QEMU immediately after the commit reply."""
from contextlib import contextmanager
from pathlib import Path
from tempfile import TemporaryDirectory
from shutil import copyfile
import os, select, subprocess, time

base = 'dist/wildlight-0.1.0-x86_64'

@contextmanager
def boot(disk,fmt,cd=False,trace=None,extra=(),ram=16):
    args=['-cdrom',base+'.iso','-boot','d'] if cd else []
    if disk:
        args+=['-drive',f'file={disk},format={fmt},if=ide,index=0']
    if trace:
        args+=['-d','int','-D',str(trace)]
    p=subprocess.Popen(['qemu-system-x86_64','-m',str(ram),'-no-reboot','-monitor','none',
                        '-display','none','-serial','stdio',*args,*extra],stdin=subprocess.PIPE,stdout=subprocess.PIPE)
    def rpc(cmd,expect=''):
        if cmd:
            p.stdin.write(cmd.encode()+b'\r')
            p.stdin.flush()
        reply=b''
        until=time.monotonic()+6
        while not reply.endswith(b'wl> ') or (cmd and cmd.encode()+b'\r\n' not in reply):
            assert select.select([p.stdout],[],[],max(0,until-time.monotonic()))[0],(cmd,reply)
            block=os.read(p.stdout.fileno(),4096)
            assert block,(cmd,reply)
            reply+=block
        assert expect.encode() in reply,(cmd,reply)
        return reply
    try:
        yield rpc,rpc('')
    finally:
        p.kill()
        p.wait()

def save(run,cmd):
    run(cmd,'yes/cancel')
    run('yes','Saved')

if __name__ == '__main__':
    with TemporaryDirectory() as folder:
        disk=Path(folder)/'disk'
        for fmt in ['img','qcow2','vdi','vmdk','iso']:
            cd=fmt=='iso'
            driver='raw' if fmt in ['img','iso'] else fmt
            copyfile('dist/wildlight-0.1.0-data.img' if cd else base+'.'+fmt,disk)
            with boot(disk,driver,cd) as (run,banner):
                assert b'IDE persistent' in banner,banner
                run('ls /','/memory/')
                run('cat /system/config.json','0.1.0')
                save(run,'write /user/identity.md elvi')
                save(run,'append /user/identity.md wildlight')
                save(run,'write /tmp/session temporary')
                save(run,'write /logs/test remove')
                save(run,'rm /logs/test')
                save(run,'note morning')
                save(run,'task build')
                run('write /user/identity.md cancelled','yes/cancel')
                run('cancel','Cancelled')
                save(run,'mark')
            with boot(disk,driver,cd) as (run,banner):
                run('cat /user/identity.md','elvi\r\nwildlight')
                run('cat /tmp/session','File not found')
                run('cat /logs/test','File not found')
                run('ls','3 Mark')
                run('cat /memory/daily/entry-01.md','morning')
                run('cat /tasks/entry-02.md','build')
            print(fmt,'cold restart PASS',flush=True)
        # Slot 18 starts at generation 1. Corrupt generation 3 after two updates.
        def damage(copy):
            with disk.open('r+b') as f:
                f.seek((256+2*18+copy)*512+80)
                f.write(b'!')
        damage(1)
        with boot(disk,'raw',True) as (run,banner):
            assert b'Recovered' in banner,banner
            assert b'wildlight' not in run('cat /user/identity.md','elvi')
        damage(0)
        before=disk.read_bytes()
        with boot(disk,'raw',True) as (run,banner):
            assert b'READ ONLY' in banner,banner
            run('note x','yes/cancel')
            run('yes','writes disabled')
        assert disk.read_bytes()==before
        before=b'?'*1474560
        disk.write_bytes(before)
        with boot(disk,'raw',True) as (run,banner):
            assert b'RAM only' in banner,banner
            save(run,'note test')
        assert disk.read_bytes()==before
        print('recovery, double corruption and unrelated disk PASS')
