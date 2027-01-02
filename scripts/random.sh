#!/bin/zsh
# random.sh [from] [to]: uses Cloud Storage in random order, one run per seed (1 to 100 without arguments).
# A failing seed is printed with its moves, and its whole output is kept in target/random/<seed>.log.
# Never start it beside another test run.
cd "${0:A:h}/.." || exit 2
mkdir -p target/random
failed=()
for seed in {${1:-1}..${2:-100}}; do
  log=target/random/$seed.log
  if RANDOM_SEED=$seed cargo test -p gcloud-ui --features driver --test all -- random::one_order --exact --nocapture >$log 2>&1; then
    rm $log
  else
    failed+=($seed)
    echo "== seed $seed"
    /usr/bin/grep -aA3 'panicked at' $log | cut -c1-200 | head -8
    /usr/bin/grep -aA200 '^random run with seed' $log | /usr/bin/grep -aE '^ +[0-9]+\.' | tail -6
  fi
done
echo "failed: ${#failed} of $(( ${2:-100} - ${1:-1} + 1 )) (seeds: $failed)"
[ $#failed -eq 0 ]
