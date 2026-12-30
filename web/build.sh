#!/usr/bin/env bash
# Build the web site, with every example cart, into web/dist/.
# To look at it: python3 -m http.server -d web/dist
set -euo pipefail
cd "$(dirname "$0")/.."
carts/build.sh
command -v clang >/dev/null || { echo "web/build.sh: the C example needs clang"; exit 1; }
# Four pixels at a time, which every browser since early 2023 can do.
RUSTFLAGS="${RUSTFLAGS:-} -C target-feature=+simd128" cargo build --release -p amigo-web --lib --target wasm32-unknown-unknown
rm -rf web/dist
mkdir -p web/dist/carts web/dist/docs
cp -r web/site/. web/dist/
cp target/wasm32-unknown-unknown/release/amigo_web.wasm web/dist/
cp docs/*.png web/dist/docs/
cp carts/out/*.wasm web/dist/carts/
# Browsers don't read text carts.
for cart in carts/wat/*.wat; do
  cargo run --quiet --release -p amigo-web --bin wat2wasm -- "$cart" "web/dist/carts/$(basename "$cart" .wat).wasm"
done
node web/check.mjs
