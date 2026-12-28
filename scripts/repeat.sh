#!/bin/zsh
# repeat.sh <test program> <part of a name> [times]: runs one test again and again, to see whether it depends on luck.
# Several can run side by side: each run is a program of its own. Build first: cargo test -p gcloud-ui --features driver --no-run
cd "${0:A:h}/.." || exit 2
[ $# -ge 2 ] || { echo "usage: repeat.sh storage part_of_a_name [times]"; exit 1; }
[ "$1" = quiet ] && target=quiet || target=all
program=$(cargo test -p gcloud-ui --features driver --test $target --no-run 2>&1 | /usr/bin/sed -nE 's/.*Executable .*\((.*)\)/\1/p')
[ -x "$program" ] || { echo "does not build"; exit 1; }
[[ "$program" = /* ]] || program="$PWD/$program"
logs="$PWD/target/repeat-$1"
cd crates/app
times=${3:-10} failed=0
for i in {1..$times}; do
  "$program" "$2" >"$logs.log" 2>&1 || { failed=$((failed + 1)); cp "$logs.log" "$logs-failed.log"; }
done
echo "$2: $failed of $times failed"
[ $failed -eq 0 ]
