"""Seed a fresh build image, never an arbitrary user drive."""
from pathlib import Path
from struct import pack_into
from zlib import crc32
def seal(block):
    pack_into('<I',block,508,crc32(block[:508]))
    return block
data=bytearray(512)
data[:16]=b'WILDLIGHT-FS-01!'
volume=seal(data)
seed={16:('/system/config.json','{"version":"0.0.10"}'),
      17:('/system/permissions.json','{"confirm":true}'),
      18:('/user/identity.md',''),19:('/user/preferences.md',''),
      20:('/user/habits.md',''),21:('/user/relationships.md',''),
      22:('/agents/demo',Path('examples/demo').read_text().rstrip()),
      23:('/agents/focus',Path('examples/focus').read_text().rstrip())}
for i in range(64):
    path,value=seed.get(i,('',''))
    for generation in (0,1):
        s=bytearray(512)
        pack_into('<4sIBBH',s,0,b'WLF1',generation,i,len(path),len(value))
        s[16:16+len(path)]=path.encode()
        s[80:80+len(value)]=value.encode()
        volume.extend(seal(s))
for path in ('dist/wildlight-0.0.10-x86_64.img','dist/wildlight-0.0.10-data.img'):
    with Path(path).open('r+b') as disk:
        disk.seek(255*512)
        disk.write(volume)
