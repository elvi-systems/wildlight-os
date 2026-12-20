#!/usr/bin/env bash
set -euo pipefail
cd "$(dirname "$0")/.."
mkdir -p build
for module in engine fs scheduler agent elf budget net; do
  rustc --edition=2021 --test "src/$module.rs" -o "build/test-$module"
  "build/test-$module"
done
# This crate includes the page pool tests along with the IPC boundary tests.
rustc --edition=2021 --test tools/ipc_units.rs -o build/test-ipc
build/test-ipc
