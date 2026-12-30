#!/usr/bin/env bash
# Makes web/site/trystero.js afresh: the library that introduces browsers to
# each other over public relays, in one file. The result is checked in, so only
# run this to move to another version. Needs npm.
set -euo pipefail
out="$(cd "$(dirname "$0")" && pwd)/site/trystero.js"
version=0.27.0
dir=$(mktemp -d)
trap 'rm -rf "$dir"' EXIT
cd "$dir"
npm init -y >/dev/null
npm install --silent --ignore-scripts=false esbuild@0.25.12 @trystero-p2p/nostr@$version @trystero-p2p/torrent@$version
cat > entry.mjs <<'JS'
export { joinRoom as byNostr, getRelaySockets as nostrSockets } from "@trystero-p2p/nostr";
export { joinRoom as byTorrent, getRelaySockets as torrentSockets } from "@trystero-p2p/torrent";
JS
{
  echo "/*! Made by web/trystero.sh: Trystero $version (https://github.com/dmotz/trystero) and what it needs."
  for p in @trystero-p2p/core @noble/secp256k1; do
    printf '\n%s\n\n' "$p"
    cat "node_modules/$p/LICENSE"
  done
  echo "*/"
} > banner.txt
npx esbuild entry.mjs --bundle --format=esm --minify --target=es2022 --outfile=bundle.js --log-level=warning
cat banner.txt bundle.js > "$out"
