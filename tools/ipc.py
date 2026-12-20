"""Run the same unprivileged worker pipeline and fault checks on both ports."""
from arm import arm
from persistence import boot,base
from tempfile import TemporaryDirectory
from pathlib import Path
from shutil import copyfile
import re
import time


def check(run):
    run('mem','10/16')
    run('spawn unknown','unknown worker')
    run('spawn echo','Spawned 1')
    run('spawn upper','Spawned 2')
    run('spawn echo','Spawned 3')
    run('link 1 2','Linked')
    run('link 2 3','Linked')
    run('link 3 1','cycle')
    run('link 1 1','cycle')
    run('link 1 9','no process')
    run('send 1 '+'a'*97,'invalid message')
    run('send 1','invalid message')
    reply=run('send 1 Mixed 9','[pid 3 #1] MIXED 9')
    assert '[pid 1 #1] Mixed 9' in reply and '[pid 2 #1] MIXED 9' in reply
    run('send 3 '+'z'*96,'[pid 3 #2] '+'z'*96)
    run('mem','13/16')
    for pid,role in enumerate(['probe','readonly','foreign'],4):
        run('spawn '+role,f'Spawned {pid}')
        run('spawn echo','process limit')
        run(f'link 3 {pid}','Linked')
        run('send 1 again',f'fault pid {pid} stopped')
        run(f'send {pid} stale','no process')
        run('ps','3 echo -> 0')
        run('mem','13/16')
    run('spawn upper','Spawned 7')
    run('send 7 private','[pid 7 #1] PRIVATE')
    run('send 1 alive','[pid 3 #6] ALIVE')
    run('unlink 1','Unlinked')
    assert '[pid 2' not in run('send 1 alone','[pid 1 #6] alone')
    run('after 100 test','Queued 1')
    run('jobs','1')
    time.sleep(.4)
    run('idle','[job 1] test')
    def tick():
        return re.search(r'timer=(\d+)',run('idle','tickless'))[1]
    before=tick()
    time.sleep(5)
    assert tick()==before
    for pid in (1,2,3,7):
        run(f'stop {pid}','Stopped process')
    run('mem','10/16')
    run('run /agents/demo','permission denied')


with TemporaryDirectory() as folder:
    disk=Path(folder)/'test.img'
    copyfile(base+'.img',disk)
    original=disk.read_bytes()
    trace=Path(folder)/'exceptions.log'
    with boot(disk,'raw',trace=trace) as (run,_):
        check(lambda cmd, expected: run(cmd, expected).decode())
    assert original==disk.read_bytes()
    log=trace.read_text()
    assert re.search(r'v=80 .*cpl=3',log)
    for code,addr in [('0005','10000'),('0007','400000'),('0005','3c000')]:
        assert re.search(rf'v=0e e={code} .*cpl=3 .*CR2=0+{addr}\b',log)
    print('Ring 3 PASS',flush=True)
    for cpu in ('cortex-a53','cortex-a72'):
        with arm(disk,cpu=cpu,trace=trace) as (run,_):
            check(run)
        assert original==disk.read_bytes()
        log=trace.read_text()
        assert '[SVC]' in log
        for addr in ('40080000','80000000','4012a000'):
            assert re.search(rf'ESR 0x24/[^\n]+\n.*FAR 0x{addr}\b',log)
        print(cpu,'EL0 PASS',flush=True)
