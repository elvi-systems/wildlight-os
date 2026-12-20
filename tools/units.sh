#!/usr/bin/env bash
set -euo pipefail
cd "$(dirname "$0")/.."
mkdir -p build
for module in engine fs pages scheduler agent; do
  rustc --edition=2021 --test "src/$module.rs" -o "build/test-$module"
  "build/test-$module"
done
