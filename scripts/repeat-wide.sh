#!/bin/zsh
# repeat-wide.sh <test program> <part of a name> [times] [side by side]: like repeat.sh, with several at once, so that
# the machine is as busy as in a full run. Only there do tests fail that don't wait for the right thing.
cd "${0:A:h}/.." || exit 2
[ $# -ge 2 ] || { echo "usage: repeat-wide.sh storage part_of_a_name [times] [side by side]"; exit 1; }
[ "$1" = quiet ] && target=quiet || target=all
cargo test -p gcloud-ui --features driver --test $target --no-run 2>&1 | tail -1
for n in {1..${4:-6}}; do zsh scripts/repeat.sh $1 $2 ${3:-10} & done
wait
