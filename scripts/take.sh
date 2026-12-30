#!/usr/bin/env bash
# Copies the files one release job made, and nothing else.
#
#   SUMS="<fingerprint>  <name> ..." scripts/take.sh <from> <to> <name pattern>
#
# SUMS is the list the making job reported (a job output, which only that job can set).
# A file that is not listed stays behind. It fails on a name outside the pattern, so one
# build can't stand in for another, and on a fingerprint that doesn't match.
set -euo pipefail
from=$1 to=$2 pattern=$3
fail() { echo "$*" >&2; exit 1; }
[[ -n ${SUMS:-} ]] || fail "No list of fingerprints for $from"
mkdir -p "$to"
while read -r sum name; do
  name=${name#\*}
  [[ $name =~ ^[A-Za-z0-9._-]+$ && $name == $pattern ]] || fail "Unexpected file name: $name"
  [[ ! -e $to/$name ]] || fail "Two jobs made $name"
  cp "$from/$name" "$to/$name"
  if command -v sha256sum >/dev/null; then got=$(sha256sum <"$to/$name"); else got=$(shasum -a 256 <"$to/$name"); fi
  [[ ${got%% *} == "$sum" ]] || fail "$name is not the file that was built"
done <<<"$SUMS"
