"""Boot actual distribution media with SeaBIOS and exercise COM1."""
import pathlib, subprocess, select, os, time
base = pathlib.Path('dist/wildlight-0.0.11-x86_64')
for fmt in ['iso','img','qcow2','vdi','vmdk']:
    image=str(base)+'.'+fmt
    args=['-cdrom',image,'-boot','d'] if fmt=='iso' else [
        '-drive',f'file={image},format={"raw" if fmt=="img" else fmt},if=ide,snapshot=on']
    vm=subprocess.Popen(['qemu-system-x86_64','-accel','tcg','-m','16','-no-reboot',
        '-display','none','-monitor','none','-serial','stdio',*args],
        stdin=subprocess.PIPE,stdout=subprocess.PIPE)
    def receive(end=b'wl> '):
        data=b''
        until=time.monotonic()+6
        while not data.endswith(end):
            if not select.select([vm.stdout],[],[],max(0,until-time.monotonic()))[0]:
                raise RuntimeError((fmt,data))
            chunk=os.read(vm.stdout.fileno(),4096)
            if not chunk: raise RuntimeError((fmt,data))
            data+=chunk
        return data
    def cmd(text,expected):
        vm.stdin.write(text+b'\r\n')
        vm.stdin.flush()
        data=receive()
        assert expected in data,(fmt,data)
        return data
    try:
        assert b'W I L D L I G H T' in receive()
        cmd(b'note private',b'yes/cancel')
        cmd(b'cancel',b'Cancelled')
        cmd(b'yes',b'Nothing pending')
        cmd(b'task compile',b'yes/cancel')
        cmd(b'yes',b'Saved')
        cmd(b'yes',b'Nothing pending')
        cmd(b'delete',b'Rejected')
        assert b'private' not in cmd(b'ls',b'1 Task compile')
        cmd(b'info',b'1/16')
        for i in range(15):
            cmd(b'mark',b'yes/cancel')
            cmd(b'yes',b'Saved')
        cmd(b'note overflow',b'memory full')
        cmd(b'info',b'16/16')
        print(fmt,'PASS',flush=True)
    finally:
        vm.kill()
        vm.wait()
