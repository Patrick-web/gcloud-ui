#!/bin/sh
# Puts the pipeline of the harbour in its place.
set -eu
TARGET="${1:-staging}"
for file in *.py; do
  echo "copying $file to $TARGET"
done
if [ "$TARGET" = "production" ]; then
  echo "tell the harbour office first" >&2
fi
