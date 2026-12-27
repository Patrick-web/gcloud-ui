#!/bin/zsh
# test.sh [--test storage] [-- part_of_a_name]: runs the app's tests and prints only what matters.
# Without arguments: everything of the app, the test programs side by side, one log each (target/test-*.log).
# Never start this twice at the same time.
cd "${0:A:h}/.." || exit 2
mkdir -p target
report() {
  /usr/bin/grep -aE '^test result|^test .*FAILED|^error' "$1" | sort -u | head -40
  /usr/bin/grep -aA6 'panicked at' "$1" | cut -c1-300 | head -60
}
if [ $# -gt 0 ]; then
  cargo test -p gcloud-ui --no-fail-fast "$@" >target/test.log 2>&1
  code=$?
  report target/test.log
  echo "exit $code"
  exit $code
fi
if ! cargo test -p gcloud-ui --no-run >target/test-build.log 2>&1; then
  report target/test-build.log
  /usr/bin/grep -aA12 '^error' target/test-build.log | head -60
  echo "exit 1 (does not build)"
  exit 1
fi
parts=(spanner storage "shell --test messages --test quiet --test components --test reuse --test iam" lib)
pids=()
for p in $parts; do
  if [ "$p" = lib ]; then args=(--lib); else args=(--test ${=p}); fi
  cargo test -p gcloud-ui --no-fail-fast $args >"target/test-${p%% *}.log" 2>&1 &
  pids+=($!)
done
code=0
for i in {1..$#parts}; do
  wait $pids[$i] || code=1
  p=${parts[$i]%% *}
  echo "== $p"
  report "target/test-$p.log"
done
echo "exit $code"
exit $code
