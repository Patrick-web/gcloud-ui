#!/bin/zsh
# Builds the app that scripts/drive.py runs. A copy, so that running tests does not replace it.
cd "${0:A:h}/.." || exit 2
cargo build -q -p gcloud-ui --features driver && cargo build -q -p fakecloud || exit 1
mkdir -p ${DRIVE_BUILD:-target/drive}
for name in gcloud-ui fakecloud; do
  cp -f target/debug/$name ${DRIVE_BUILD:-target/drive}/$name.new && mv -f ${DRIVE_BUILD:-target/drive}/$name.new ${DRIVE_BUILD:-target/drive}/$name
done
echo built
