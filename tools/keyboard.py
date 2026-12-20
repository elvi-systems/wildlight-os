"""Drive the PS/2 keyboard via QEMU monitor and save the real VGA frame."""
import subprocess,time,pathlib
with open('build/keyboard.log','w') as log:
    vm=subprocess.Popen(['qemu-system-x86_64','-m','16','-cdrom','dist/wildlight-0.0.11-x86_64.iso','-boot','d','-drive','file=dist/wildlight-0.0.11-data.img,format=raw,if=ide,snapshot=on','-display','none','-serial','file:build/keyboard.log','-monitor','stdio'],stdin=subprocess.PIPE,stdout=subprocess.DEVNULL,text=True)
    def send(cmd):
        vm.stdin.write(cmd+'\n')
        vm.stdin.flush()
    try:
        time.sleep(2)
        for command in ('abi','run /agents/demo','run /agents/demo task','yes','ls','batch show spin resume','watchdog','idle','mem'):
            for key in command+'\n':
                send('sendkey '+{' ':'spc','/':'slash','\n':'ret'}.get(key,key)+' 35')
                time.sleep(.12)
        time.sleep(.3)
        send('screendump build/screen.ppm')
        time.sleep(.5)
        log=pathlib.Path('build/keyboard.log').read_text()
        assert 'permission denied' in log and '1 Task measure idle current' in log and 'tickless' in log and 'peak 12' in log and 'stops=1' in log and 'resumed' in log,log
    finally:
        vm.kill()
        vm.wait()
