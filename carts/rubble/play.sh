#!/usr/bin/env bash
# Plays a run a few ticks at a time, from a shell: the game waits between orders.
#
#   rubble/play.sh start DIR [SEED [CLASS]]   sit down (CLASS is 0 to 8)
#   rubble/play.sh DIR ORDER...               give orders, each one an argument
#   rubble/play.sh DIR quit
#   rubble/play.sh film DIR [LUMEN]           make a replay of it, to watch
#
# Orders (places are as seen from the player, down is positive):
#   roam [SECS [LOW]]     go on and fight until there is something to decide, or
#                         health is under LOW
#   on [SECS]             go on until a foe, another room, or a hurt
#   go DX DY [SECS]       walk to a place
#   fight [SECS [LOW]]    fight whoever is near, with a person's reflexes
#   mash [SECS [LOW]]     the same, never dodging
#   hold KEYS TICKS [DX DY] [wN]
#                         hold keys: L R U D move, J jump, A strike, S special,
#                         V dodge, T tool, W next tool, E use. Aims at the nearest
#                         foe, or at DX DY. With w20, stops 20 ticks into a wind-up
#   use, take N, draught, leave
#                         a site or waystone, card N, a draught at a waystone
#   look FILE.ppm [W H]   a picture: the player is white, foes are red
#
# The same orders on the same seed always play out the same way. What was pressed
# is written to DIR/tape; `film` has the cart play that and lumen record it, with
# a mark at each new place and boss, as DIR/replays/rubble-N.replay. It takes a
# minute to build, and then a quarter of the time that the run took or so.
set -euo pipefail

if [[ ${1:-} == start && $# -ge 2 ]]; then
  mkdir -p "$2"
  dir=$(cd "$2" && pwd)
  export SEAT=$dir SEED=${3:-1} CLASS=${4:-0}
  cd "$(dirname "$0")"
  rm -f "$dir/out"
  : >"$dir/in"
  args=(test -p rubble --lib --release --target "$(rustc -vV | sed -n 's/^host: //p')")
  cargo "${args[@]}" --no-run
  nohup cargo "${args[@]}" -- --exact tests_seat::seat --ignored >"$dir/log" 2>&1 &
  until grep -q '^#0$' "$dir/out" 2>/dev/null; do sleep 0.1; done
  cat "$dir/out"
  exit
fi

if [[ ${1:-} == film && -s ${2:-}/tape ]]; then
  dir=$(cd "$2" && pwd)
  lumen=${3:-$(dirname "$0")/../../target/release/lumen}
  [[ -x $lumen ]] || { echo "no $lumen: build it, or say where it is"; exit 1; }
  lumen=$(cd "$(dirname "$lumen")" && pwd)/$(basename "$lumen")
  cd "$(dirname "$0")"
  RUBBLE_TAPE=$dir/tape cargo build --release -p rubble --features tape --target-dir ../target/tape
  cp ../target/tape/wasm32-unknown-unknown/release/rubble.wasm "$dir/"
  cd "$dir"
  # It quits by itself at the end.
  "$lumen" rubble.wasm --headless --record --mark-traces --frames 1000000
  "$lumen" --replays .
  exit
fi

[[ $# -ge 2 && -f $1/in ]] || { sed -n '2,/^set/{/^set/d;s/^# \{0,1\}//;p}' "$0"; exit 1; }
dir=$1
shift
for order in "$@"; do
  echo "$order" >>"$dir/in"
  [[ $order == quit ]] && exit
  n=$(wc -l <"$dir/in")
  until grep -q "^#$n\$" "$dir/out"; do
    if grep -q FAILED "$dir/log"; then
      cat "$dir/log"
      exit 1
    fi
    sleep 0.05
  done
  awk -v from="#$((n - 1))" -v to="#$n" '$0 == to { exit } on; $0 == from { on = 1 }' "$dir/out"
done
