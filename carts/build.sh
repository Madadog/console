#!/usr/bin/env bash
# Build every example cart into carts/out/.
set -euo pipefail
cd "$(dirname "$0")"
mkdir -p out
cargo build --release
cp target/wasm32-unknown-unknown/release/{showcase,plasma,dodge,sixfold,loopbox,relay,glean,dreamlog,rubble,octave,solids,topple,rubble3d}.wasm out/
cp wat/bounce.wat out/
if command -v clang >/dev/null; then
  clang --target=wasm32 -O2 -nostdlib -I ../sdk -Wl,--no-entry \
    -Wl,--export=init -Wl,--export=update -Wl,--export=draw -Wl,--allow-undefined \
    -o out/hello_c.wasm c/hello.c
else
  echo "clang not found; skipping the C example"
fi
ls -l out
