#!/bin/sh
# Signs a version that GitHub has built, and makes it known to every computer.
#     tools/sign.sh 27.0.1
# The runners leave a draft of the release (.github/workflows/build.yml). Computers
# take only what is signed with keys/astraos-ota.key, which is on this computer and
# nowhere else. (With the secret ASTRA_OTA_KEY the runners sign by themselves.)
set -eu
cd "$(dirname "$0")/.."; v=${1:?which version?}; d=build/release/$v; mkdir -p "$d/new"
[ -s keys/astraos-ota.key ] || { echo "there is no keys/astraos-ota.key here" >&2; exit 1; }
gh release download "v$v" -D "$d/new" --skip-existing -p "astraOS-$v.iso" -p "astraOS-$v.tnuup" -p SHA256SUMS
(cd "$d/new" && shasum -a 256 -c SHA256SUMS)
cargo run -q --release -p release -- make --version "$v" --bundle "$d/new/astraOS-$v.tnuup" --iso "$d/new/astraOS-$v.iso" --notes "docs/releases/$v.txt" --out "$d"
gh release upload "v$v" --clobber "$d/stable.manifest" "$d/stable.manifest.sig"
gh release edit "v$v" --draft=false --latest
echo "astraOS $v is out: https://github.com/tnuproject/astraos/releases/tag/v$v"
