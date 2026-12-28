#!/bin/sh
# The boot loader (Limine, BSD-2-Clause) into build/limine: its files, and the
# tool that makes a disk start on computers from before UEFI.
set -e
cd "$(dirname "$0")/.."; V=v12.12.0 SUM=112c67884dcd7c9d3c2305fa039776915ac1bd7d3eb971cb3e744ebb9218ad30
mkdir -p build/limine; f=build/limine.tar.xz; curl -fsSL --retry 5 -o $f https://github.com/limine-bootloader/limine/releases/download/$V/limine-binary.tar.xz
[ "$( (sha256sum $f 2>/dev/null || shasum -a 256 $f) | cut -c1-64)" = $SUM ] || { echo "Limine is not what it should be"; exit 1; }
tar xf $f -C build/limine --strip-components=1; rm $f; make -s -C build/limine
