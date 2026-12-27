#!/bin/sh
# Fetch Rust's standard library for the system (musl) into toolchain/sysroot;
# with ASTRA_ARCH=aarch64 the one for 64-bit ARM, beside the other.
# Nothing is installed on this machine.
set -e
cd "$(dirname "$0")/.."
v=$(rustc --version | cut -d' ' -f2); t=${ASTRA_ARCH:-x86_64}-unknown-linux-musl
at=toolchain/sysroot/lib/rustlib/$t
[ -d "$at/lib" ] && [ "$(cat "$at/version" 2>/dev/null)" = "$v" ] && exit 0
mkdir -p toolchain/dl toolchain/sysroot/lib/rustlib
f=toolchain/dl/std-$v-$t.tar.xz
[ -f "$f" ] || curl -fsSL -A curl/8 -o "$f" "https://static.rust-lang.org/dist/rust-std-$v-$t.tar.xz"
want=$(curl -fsSL -A curl/8 "https://static.rust-lang.org/dist/rust-std-$v-$t.tar.xz.sha256" | cut -d' ' -f1)
[ "$(shasum -a 256 "$f" | cut -d' ' -f1)" = "$want" ] || { echo "checksum of $f is wrong" >&2; exit 1; }
tar -xf "$f" -C toolchain/dl
rm -rf "${at:?}"; cp -R "toolchain/dl/rust-std-$v-$t/rust-std-$t/lib/rustlib/$t" toolchain/sysroot/lib/rustlib/
echo "$v" > "$at/version"
