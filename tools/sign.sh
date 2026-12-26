#!/bin/sh
# Signs a version that GitHub has built, and makes it known to every computer.
#     tools/sign.sh 27.0.1
# The runners leave a draft of the release (.github/workflows/build.yml). Computers
# take only what is signed with keys/astraos-ota.key, which is on this computer and
# nowhere else. (With the secret ASTRA_OTA_KEY the runners sign by themselves.)
# The image stays at GitHub: its sum has to be the same in the list of the runner and
# at GitHub, which counts it when it arrives. Look at the pictures of the run first.
set -eu
cd "$(dirname "$0")/.."; v=${1:?which version?}; d=build/release/$v; mkdir -p "$d/new"
[ -s keys/astraos-ota.key ] || { echo "there is no keys/astraos-ota.key here" >&2; exit 1; }
gh release download "v$v" -D "$d/new" --clobber -p SHA256SUMS
gh release download "v$v" -D "$d/new" --skip-existing -p "astraOS-$v.tnuup"
(cd "$d/new" && grep " astraOS-$v.tnuup\$" SHA256SUMS | shasum -a 256 -c -)
sum=$(sed -n "s/^\([0-9a-f]\{64\}\)  *astraOS-$v.iso\$/\1/p" "$d/new/SHA256SUMS")
there=$(gh release view "v$v" --json assets -q ".assets[]|select(.name==\"astraOS-$v.iso\")|(.size|tostring)+\":\"+(.digest|ltrimstr(\"sha256:\"))")
[ -n "$sum" ] && [ "${there#*:}" = "$sum" ] || { echo "the image at GitHub is not the one that was built" >&2; exit 1; }
cargo run -q --release -p release -- make --version "$v" --bundle "$d/new/astraOS-$v.tnuup" --iso "$there" --notes "docs/releases/$v.txt" --out "$d"
gh release upload "v$v" --clobber "$d/stable.manifest" "$d/stable.manifest.sig"
gh release edit "v$v" --draft=false --latest
echo "astraOS $v is out: https://github.com/tnuproject/astraos/releases/tag/v$v"
