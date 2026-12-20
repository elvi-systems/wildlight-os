#!/usr/bin/env bash
set -euo pipefail
cd "$(dirname "$0")"
mkdir -p dist
base=dist/wildlight-0.1.0-aarch64
args=()
if [[ -n ${ARM_SYSROOT:-} ]]; then args+=(--sysroot "$ARM_SYSROOT"); fi
bash user/build.sh "$base" --target aarch64-unknown-none-softfloat "${args[@]}"
export WILD_RUNTIME="$PWD/$base-agent.elf"
rustc --edition=2021 --target aarch64-unknown-none-softfloat "${args[@]}" \
 -C strip=symbols -C opt-level=z -C lto -C panic=abort -C relocation-model=static \
 -C link-arg=-zmax-page-size=4096 -C linker=ld.lld -C linker-flavor=ld.lld -C link-arg=-Tsrc/arm64.ld src/main.rs -o "$base.elf"
llvm-objcopy -O binary "$base.elf" "$base.bin"
(
 cd dist
 if [[ -f SHA256SUMS ]]; then sed -i '/-aarch64/d' SHA256SUMS; fi
 sha256sum wildlight-0.1.0-aarch64-agent.elf wildlight-0.1.0-aarch64.{elf,bin} >> SHA256SUMS
)
