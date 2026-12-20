"""Integration tests on a private disk copy. No changes to the release files."""
from pathlib import Path
from tempfile import TemporaryDirectory
from shutil import copyfile
from persistence import boot, save, base

with TemporaryDirectory() as folder:
    disk = Path(folder)/'test.img'
    copyfile(base+'.img', disk)
    initial = disk.read_bytes()
    with boot(disk,'raw') as (run,_):
        run('run /agents/demo','permission denied')
        run('run /agents/demo note','permission denied')
        run('run /agents/demo task','[yes/cancel]')
        run('cancel','Cancelled')
        run('yes','Nothing pending')
        run('task stale','yes/cancel')
        run('run /agents/missing task','not found')
        run('yes','Nothing pending')
        run('write /user/identity.md stale','yes/cancel')
        run('run /agents/demo task task','duplicate permission')
        run('yes','Nothing pending')
        run('run /agents/focus read=/user/identity.md show','path denied')
        run('run /agents/focus read=/user/preferences.md show','Agent skipped')
        run('run /agents/../system/config.json','invalid name')
        run('run /agents/demo read=/system/permissions.json','invalid read scope')
        run('mem','peak 10')
    assert initial==disk.read_bytes(), 'denied or cancelled run changed the disk'
    print('No disk changes on denial, skip or cancel',flush=True)
    with boot(disk,'raw') as (run,_):
        save(run,'write /user/preferences.md focus')
        run('run /agents/focus read=/user/preferences.md show','[agent output] silent mode')
        run('run /agents/focus show','permission denied')
        save(run,'write /agents/local set hello')
        save(run,'append /agents/local sys 3')
        save(run,'run /agents/local note')
        run('yes','Nothing pending')
        save(run,'append /agents/local sys 4')
        run('run /agents/local note task','one proposal only')
        run('yes','Nothing pending')
        save(run,'write /agents/local sys 5')
        save(run,'run /agents/local mark')
        save(run,'run /agents/demo task')
        run('mem','peak 10')
        run('idle','tickless')
    with boot(disk,'raw') as (run,_):
        response=run('ls','3 Task measure idle current')
        assert b'1 Note hello' in response and b'2 Mark' in response
        run('run /agents/local','permission denied')
        run('cat /tasks/entry-03.md','measure idle current')
        run('info','3/16')
    print('Agent ABI, scope lifetime, rollback and persistence PASS')
