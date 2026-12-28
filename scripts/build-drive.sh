#!/bin/zsh
# Builds the app that scripts/drive.py runs. A copy, so that running tests does not replace it.
cd "${0:A:h}/.." || exit 2
# One call, with a test program named: only then cargo chooses the same features as for the tests, and
# reuses that build. Two separate calls built the app and most libraries a second time.
cargo build -q -p gcloud-ui -p fakecloud --features gcloud-ui/driver --bin gcloud-ui --bin fakecloud --test quiet || exit 1
mkdir -p ${DRIVE_BUILD:-target/drive}
for name in gcloud-ui fakecloud; do
  cp -f target/debug/$name ${DRIVE_BUILD:-target/drive}/$name.new && mv -f ${DRIVE_BUILD:-target/drive}/$name.new ${DRIVE_BUILD:-target/drive}/$name
done
echo built
