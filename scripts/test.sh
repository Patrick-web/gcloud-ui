#!/bin/zsh
# test.sh [--test storage] [-- part_of_a_name]: runs the app's tests and prints only what matters.
# The whole output stays in target/test.log. Never run two of these at the same time.
cd "${0:A:h}/.." || exit 2
mkdir -p target
cargo test -p gcloud-ui --no-fail-fast "$@" >target/test.log 2>&1
code=$?
/usr/bin/grep -aE '^test result|^test .*FAILED|^error' target/test.log | sort -u | head -40
/usr/bin/grep -aA6 'panicked at' target/test.log | cut -c1-300 | head -60
echo "exit $code"
exit $code
