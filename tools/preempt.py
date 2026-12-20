"""Require hardware IRQs in user mode, fair rotation, progress and quiet idle."""
from pathlib import Path
from tempfile import TemporaryDirectory
from shutil import copyfile
import re
import time
from arm import arm, prefix
from persistence import boot, base, save


def check(run):
    run('watchdog','quantum=50ms limit=4 preemptions=0 stops=0')
    save(run,'write /agents/ok set other job')
    save(run,'append /agents/ok sys 2')
    run('task stale','yes/cancel')
    run('batch show spin /agents/missing','not found')
    run('yes','Nothing pending')
    run('batch show spin spin spin spin spin','batch limit')
    run('batch task /agents/demo','use batch show')
    run('batch show /agents/demo','permission denied')
    run('yes','Nothing pending')
    run('mem','10/16')
    text=run('batch show spin resume /agents/ok resume','watchdog stopped')
    assert re.findall(r'\[lane (\d)\]',text)==list('1234'+'124'+'124'+'1'),text
    assert text.count('resumed')==2 and '[lane 3] other job' in text,text
    run('watchdog','preemptions=8 stops=1')
    run('mem','10/16')
    run('after 100 heartbeat','Queued 1')
    text=run('batch show spin spin /agents/ok','watchdog stopped')
    assert text.count('watchdog stopped')==2,text
    assert text.index('[job 1] heartbeat')<text.index('watchdog stopped'),text
    run('watchdog','stops=3')
    run('jobs','No jobs')
    for i in range(4):
        run('spawn upper',f'Spawned {i+1}')
    run('batch show spin spin spin','no page')
    run('mem','14/16')
    run('batch show resume /agents/ok','resumed')
    run('send 1 alive','ALIVE')
    for i in range(4):
        run(f'stop {i+1}','Stopped process')
    run('run /agents/demo task','yes/cancel')
    run('cancel','Cancelled')
    run('mem','10/16')
    def counter():
        return re.search(r'timer=(\d+)',run('idle','tickless'))[1]
    before=counter()
    time.sleep(5)
    assert counter()==before


with TemporaryDirectory() as tmp:
    log=Path(tmp)/'irq'
    disk=Path(tmp)/'disk.img'
    for cpu in ('x86_64','cortex-a53','cortex-a72'):
        x=cpu=='x86_64'
        copyfile(base+'.img' if x else prefix+'-data.img',disk)
        with (boot(disk,'raw',trace=log) if x else arm(disk,cpu=cpu,trace=log)) as (cmd,_):
            check((lambda s,e:cmd(s,e).decode()) if x else cmd)
        trace=log.read_text()
        pattern=(r'v=20 .*cpl=3 IP=0023:0+40[23][0-9a-f]{3}' if x else
                 r'\[IRQ\].*\n.*from EL0 to EL1\n.*\n.*\n.*ELR 0x8000[23][0-9a-f]{3}')
        hits=len(re.findall(pattern,trace))
        assert hits>=18,hits
        print(cpu,hits,'user timer IRQs, resume, isolation, watchdog, zero idle delta PASS',flush=True)
