"""Measure delivered timer interrupts, not power. Exercise live scheduled work."""
import os, select, subprocess, time, sys
from pathlib import Path
from contextlib import contextmanager

@contextmanager
def machine(version):
    trace=Path('build')/f'irq-{version}.log'
    disk=f'dist/wildlight-{version}-x86_64.img'
    p=subprocess.Popen(['qemu-system-x86_64','-m','16','-accel','tcg','-no-reboot',
        '-drive',f'file={disk},format=raw,if=ide,snapshot=on','-monitor','none',
        '-display','none','-serial','stdio','-d','int','-D',str(trace)],
        stdin=subprocess.PIPE,stdout=subprocess.PIPE)
    def request(cmd='',expect=''):
        if cmd:
            p.stdin.write(cmd.encode()+b'\r')
            p.stdin.flush()
        raw=b''
        until=time.monotonic()+5
        while not raw.endswith(b'wl> ') or (cmd and cmd.encode()+b'\r\n' not in raw):
            assert select.select([p.stdout],[],[],max(0,until-time.monotonic()))[0],(cmd,raw)
            block=os.read(p.stdout.fileno(),8192)
            assert block,(cmd,raw)
            raw+=block
        reply=raw.decode()
        assert expect in reply,(cmd,reply,expect)
        return reply
    def interrupts():
        return trace.read_bytes().count(b'Servicing hardware INT=0x20')
    try:
        request('',version)
        yield request,interrupts
    finally:
        p.kill()
        p.wait()

def idle(version,seconds):
    with machine(version) as (run,ticks):
        time.sleep(.3)
        baseline=ticks()
        start=time.monotonic()
        time.sleep(seconds)
        delta=ticks()-baseline
        print(f'{version}: {delta} timer IRQs in {time.monotonic()-start:.3f} seconds',flush=True)
        run('info','IDE persistent')
        return delta

if '--compare' in sys.argv:
    assert idle('0.0.10',5)==0
assert idle('0.0.11',5)==0
with machine('0.0.11') as (run,ticks):
    run('idle','tickless')
    run('mem','10/16')
    run('after 0 invalid','Rejected')
    run('idle','tickless')
    run('audit','Queued 1')
    run('after 120 hello','Queued 2')
    run('mem','11/16')
    run('jobs','#2')
    time.sleep(1.35)
    reply=run('mem','10/16')
    assert reply.index('[job 2] hello')<reply.index('audit OK'),reply
    run('every 150 pulse','Queued 3')
    time.sleep(.68)
    reply=run('kill 3','Stopped 3')
    assert reply.count('[job 3] pulse')>=2,reply
    run('jobs','No jobs')
    run('idle','tickless')
    run('mem','peak 11')
    for i in range(4,20):
        run('after 60000 pending',f'Queued {i}')
    run('every 50 excess','queue full')
    run('mem','11/16')
    for i in range(4,20):
        run(f'kill {i}',f'Stopped {i}')
    run('mem','10/16')
    n=ticks()
    time.sleep(1)
    assert ticks()==n
    run('idle','tickless')
    run('after 100 final','Queued 20')
    time.sleep(.35)
    run('jobs','[job 20] final')
    run('idle','tickless')
    print('jobs, page reclamation, capacity, restart and return to idle PASS')
