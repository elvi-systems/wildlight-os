#!/usr/bin/env bash
set -euo pipefail
cd "$(dirname "$0")"
mkdir -p build/cd dist
base=dist/wildlight-0.1.0-x86_64
bash user/build.sh "$base"
export WILD_RUNTIME="$PWD/$base-agent.elf"
rustc --edition=2021 -C strip=symbols -C opt-level=z -C lto -C panic=abort -C relocation-model=static \
  -C no-redzone=yes -C linker=ld -C linker-flavor=ld -C link-arg=-Tsrc/kernel.ld \
  src/main.rs -o "$base.elf"
objcopy -O binary "$base.elf" "$base.bin"
sectors=$(( ($(stat -c%s "$base.bin")+511)/512 ))
(( sectors > 0 && sectors <= 248 ))
as --32 --defsym SECTORS="$sectors" src/boot.S -o build/boot.o
ld -m elf_i386 -Ttext 0x7c00 build/boot.o -o build/boot.elf
objcopy -O binary -j .text build/boot.elf build/boot.bin
test "$(stat -c%s build/boot.bin)" = 512
cat build/boot.bin "$base.bin" > "$base.img"
truncate -s 1474560 "$base.img"
cp "$base.img" build/cd/boot.img
truncate -s 0 dist/wildlight-0.1.0-data.img
truncate -s 1474560 dist/wildlight-0.1.0-data.img
python3 tools/volume.py
cp LICENSE notices/Rust-MIT.txt build/cd/
xorriso -as mkisofs -quiet -V WILDLIGHT -b boot.img -c boot.cat -o "$base.iso" build/cd
for fmt in qcow2 vdi vmdk; do
 qemu-img convert -f raw -O "$fmt" "$base.img" "$base.$fmt"
done
(cd dist; sha256sum wildlight-0.1.0-x86_64-agent.elf wildlight-0.1.0-x86_64.{bin,elf,img,iso,qcow2,vdi,vmdk} wildlight-0.1.0-data.img >SHA256SUMS)
