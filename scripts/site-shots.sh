#!/bin/zsh
# The pictures of the home page and the README, from the real app and invented data.
# Writes site/img/<name>-{light,dark}.webp. Needs cwebp.
set -e
cd ${0:A:h}/..
zsh scripts/build-drive.sh
python3 scripts/drive.py scripts/drive/site.txt
python3 scripts/drive.py scripts/drive/site-bigquery.txt
mkdir -p site/img
for name in spanner storage iam logging scheduler palette registry secrets run pubsub bigquery; do
  for mode in light dark; do
    cwebp -quiet -q 86 docs/screens/site/$name-$mode-1440.png -o site/img/$name-$mode.webp
  done
done
du -sh site/img
