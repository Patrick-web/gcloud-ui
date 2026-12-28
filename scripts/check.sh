#!/bin/zsh
# The gate. Runs every check, then prints one line per tool. Exit code 0 only when all is well.
cd "${0:A:h}/.." || exit 2
failed=0
step() {
  local name=$1; shift
  local log=target/check-${name// /-}.log
  mkdir -p target
  if "$@" >"$log" 2>&1; then
    echo "ok    $name"
  else
    echo "FAIL  $name (see $log)"
    grep -E '^(error|warning|test .*FAILED|Diff in|failures:)' "$log" | head -20
    failed=1
  fi
}
step format cargo fmt --all --check
step clippy cargo clippy --workspace --all-targets --features gcloud-ui/driver -- -D warnings
step tests cargo test --workspace --features gcloud-ui/driver --no-fail-fast
step "release build" cargo build --release -p gcloud-ui
python3 scripts/evidence.py || failed=1
if [ $failed = 0 ]; then echo "CHECK PASS"; else echo "CHECK FAIL"; fi
exit $failed
