"""Exercise offline install, persistence, least privilege and local conflicts."""
from arm import arm,prefix
from persistence import boot,base,save
from tempfile import TemporaryDirectory
from pathlib import Path

for cpu in ('x86_64','cortex-a53','cortex-a72'):
    with TemporaryDirectory() as tmp:
        disk=Path(tmp)/'module.img'
        x=cpu=='x86_64'
        disk.write_bytes(Path(base+'.img' if x else prefix+'-data.img').read_bytes())
        def start():
            return boot(disk,'raw') if x else arm(disk,cpu=cpu)
        with start() as (r,_):
            r('module list','urgent 1.0.0 available')
            r('module info urgent','read=/tmp/inbox task')
            r('module install urgent','yes/cancel')
            r('cancel','Cancelled')
            r('module run urgent','Rejected')
            for name in ('urgent','bookmark','status'):
                save(r,'module install '+name)
        with start() as (r,_):
            r('module list','urgent 1.0.0 installed')
            r('module run bookmark mark','yes/cancel')
            r('module run urgent task','Denied')
            r('yes','Nothing pending')
            save(r,'write /tmp/status OK')
            r('module run status read=/tmp/status show','[agent output] OK')
            save(r,'write /tmp/inbox normal')
            cmd='module run urgent read=/tmp/inbox task'
            r(cmd,'Agent skipped')
            save(r,'write /tmp/inbox URGENT recharge')
            r(cmd,'URGENT recharge [yes/cancel]')
            r('yes','Saved')
            save(r,'module remove urgent')
            save(r,'write /agents/mod-status local')
            for verb in ('install','remove','run'):
                r('module '+verb+' status','conflict')
            r('cat /agents/mod-status','local')
        with start() as (r,_):
            r('module list','urgent 1.0.0 available')
        print(cpu,'modules PASS')
