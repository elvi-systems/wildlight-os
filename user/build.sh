#!/usr/bin/env bash
set -eu
base=$1
shift
case "$base" in
 *x86_64) va=0x402000; ld=ld;;
 *aarch64) va=0x80002000; ld=ld.lld;;
 *) exit 1;;
esac
rustc --edition=2021 "$@" -A dead_code --cfg wild_runtime -C opt-level=z -C lto -C panic=abort -C relocation-model=static \
 -C no-redzone=yes -C strip=symbols -C linker="$ld" -C linker-flavor="$ld" \
 -C link-arg=-N -C link-arg=--defsym=USER_BASE="$va" -C link-arg=-Tuser/user.ld \
 user/runtime.rs -o "$base-agent.elf"
