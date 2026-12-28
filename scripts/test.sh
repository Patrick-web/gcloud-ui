#!/bin/zsh
# test.sh [--test storage] [-- part_of_a_name]: runs the app's tests and prints only what matters.
# Without arguments: everything of the app, in groups side by side, one log each (target/test-*.log).
# The interaction tests are one program, "all", with one module per tool: "--test storage" means those of that module.
# Built with the driver feature, like the app for the photos, so that the app is compiled once for both.
# Never start this twice at the same time.
cd "${0:A:h}/.." || exit 2
mkdir -p target
build=(-p gcloud-ui --features driver)
report() {
  /usr/bin/grep -aE '^test result|^test .*FAILED|^error' "$1" | sort -u | head -40
  /usr/bin/grep -aA6 'panicked at' "$1" | cut -c1-300 | head -60
}
if [ $# -gt 0 ]; then
  if [ "$1" = --test ] && [ "$2" != all ] && [ "$2" != quiet ]; then
    tool=$2 part=
    shift 2
    [ "$1" = -- ] && shift
    part=$1
    names=($(cargo test $build --test all -- --list 2>target/test.log | /usr/bin/sed -n 's/: test$//p' |
      /usr/bin/grep "^$tool::" | /usr/bin/grep -F -- "$part"))
    if [ $#names -eq 0 ]; then
      report target/test.log
      echo "exit 1 (no test of $tool has \"$part\" in its name, or it does not build)"
      exit 1
    fi
    set -- --test all -- --exact $names
  fi
  cargo test $build --no-fail-fast "$@" >target/test.log 2>&1
  code=$?
  report target/test.log
  echo "exit $code"
  exit $code
fi
if ! cargo test $build --no-run >target/test-build.log 2>&1; then
  report target/test-build.log
  /usr/bin/grep -aA12 '^error' target/test-build.log | head -60
  echo "exit 1 (does not build)"
  exit 1
fi
# The third group takes every module that the first two don't, so a new tool is never left out.
parts=("spanner|--test all -- spanner::" "storage|--test all -- storage::"
  "rest|--test all --test quiet -- --skip spanner:: --skip storage::" "lib|--lib")
pids=()
for p in $parts; do
  cargo test $build --no-fail-fast ${=p#*|} >"target/test-${p%%|*}.log" 2>&1 &
  pids+=($!)
done
code=0
for i in {1..$#parts}; do
  wait $pids[$i] || code=1
  p=${parts[$i]%%|*}
  echo "== $p"
  report "target/test-$p.log"
done
echo "exit $code"
exit $code
