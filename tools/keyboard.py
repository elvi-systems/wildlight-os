"""Drive the PS/2 keyboard via QEMU monitor and save the real VGA frame."""
import subprocess,time,pathlib
with open('build/keyboard.log','w') as log:
    vm=subprocess.Popen(['qemu-system-x86_64','-m','16','-cdrom','dist/wildlight-0.0.2-x86_64.iso','-boot','d','-drive','file=dist/wildlight-0.0.2-data.img,format=raw,if=ide,snapshot=on','-display','none','-serial','file:build/keyboard.log','-monitor','stdio'],stdin=subprocess.PIPE,stdout=subprocess.DEVNULL,text=True)
    def send(cmd):
        vm.stdin.write(cmd+'\n')
        vm.stdin.flush()
    try:
        time.sleep(2)
        for command in ('task boot','yes','ls','ls /user','ls /tasks','info'):
            for key in command+'\n':
                send('sendkey '+{' ':'spc','/':'slash','\n':'ret'}.get(key,key)+' 35')
                time.sleep(.12)
        time.sleep(.3)
        send('screendump build/screen.ppm')
        time.sleep(.5)
        assert '1 Task boot' in pathlib.Path('build/keyboard.log').read_text()
    finally:
        vm.kill()
        vm.wait()
