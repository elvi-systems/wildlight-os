"""Test packaged runtimes and trace actual user-mode exits on disposable copies."""
from pathlib import Path
from tempfile import TemporaryDirectory
import re
from arm import arm, prefix
from persistence import boot, save


def exercise(run):
    run('abi', 'ELF user mode')
    run('run /agents/demo', 'permission denied')
    run('run /agents/demo task', 'yes/cancel')
    run('cancel', 'Cancelled')
    run('mem', '10/16')
    save(run, 'write /user/preferences.md focus')
    run('run /agents/focus read=/user/preferences.md show', 'silent mode')
    run('run /agents/focus read=/user/identity.md show', 'path denied')
    run('run /agents/focus show', 'permission denied')
    save(run, 'write /agents/local set '+'x'*96)
    save(run, 'append /agents/local sys 2')
    save(run, 'append /agents/local sys 3')
    run('run /agents/local show', 'permission denied')
    run('yes', 'Nothing pending')
    run('run /agents/local show note', '[agent output] '+'x'*96)
    run('cancel', 'Cancelled')
    for i in range(4):
        run('spawn upper',f'Spawned {i+1}')
    run('after 60000 sleeping','Queued 1')
    for _ in range(4):
        run('run /agents/demo task', 'yes/cancel')
        run('cancel', 'Cancelled')
        run('send 1 ping','PING')
    run('mem','peak 16')
    run('kill 1','Stopped 1')
    for i in range(4):
        run(f'stop {i+1}','Stopped process')
    run('mem','10/16')
    run('idle','tickless')


with TemporaryDirectory() as tmp:
    log=Path(tmp)/'trace'
    disk=Path(tmp)/'disk.img'
    kernel=Path(tmp)/'kernel.bin'
    for cpu in ('x86_64','cortex-a53','cortex-a72'):
        x86=cpu=='x86_64'
        stem=prefix+('-x86_64' if x86 else '-aarch64')
        runtime=Path(stem+'-agent.elf').read_bytes()
        raw=Path(stem+('.img' if x86 else '.bin')).read_bytes()
        assert raw.count(runtime)==1
        disk.write_bytes(raw if x86 else Path(prefix+'-data.img').read_bytes())
        with (boot(disk,'raw',trace=log) if x86 else arm(disk,cpu=cpu,trace=log)) as (run,_):
            exercise(run)
        trace=log.read_text()
        pattern=(r'v=80 .*cpl=3 IP=0023:0+40[23][0-9a-f]{3}' if x86 else
                 r'\[SVC\].*\n.*from EL0 to EL1\n.*\n.*\n.*ELR 0x8000[23][0-9a-f]{3}')
        assert len(re.findall(pattern,trace))>=10
        # Turn the sole RX segment into RWX in a private copy before boot.
        bad=bytearray(raw)
        bad[raw.index(runtime)+68]=7
        (disk if x86 else kernel).write_bytes(bad)
        before=disk.read_bytes()
        with (boot(disk,'raw') if x86 else arm(disk,cpu=cpu,kernel=str(kernel))) as (run,_):
            run('run /agents/demo task','invalid runtime ELF')
            run('yes','Nothing pending')
            run('mem','10/16')
            run('spawn upper','Spawned 1')
            run('send 1 ok','OK')
        assert before==disk.read_bytes()
        print(cpu,'user exits, grants, full arena, teardown, RWX rejection PASS',flush=True)
