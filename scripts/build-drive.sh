#!/bin/zsh
# Builds the app that scripts/drive.py runs. A copy, so that running tests does not replace it.
cd "${0:A:h}/.." || exit 2
cargo build -q -p gcloud-ui --features driver && cargo build -q -p fakecloud || exit 1
mkdir -p target/drive
for name in gcloud-ui fakecloud; do
  cp -f target/debug/$name target/drive/$name.new && mv -f target/drive/$name.new target/drive/$name
done
echo built
