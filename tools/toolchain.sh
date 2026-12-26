#!/bin/sh
# Fetch Rust's standard library for the system (musl) into toolchain/sysroot.
# Nothing is installed on this machine.
set -e
cd "$(dirname "$0")/.."
v=$(rustc --version | cut -d' ' -f2); t=x86_64-unknown-linux-musl
[ -d "toolchain/sysroot/lib/rustlib/$t/lib" ] && [ "$(cat toolchain/sysroot/version 2>/dev/null)" = "$v" ] && exit 0
mkdir -p toolchain/dl toolchain/sysroot
f=toolchain/dl/std-$v.tar.xz
[ -f "$f" ] || curl -fsSL -A curl/8 -o "$f" "https://static.rust-lang.org/dist/rust-std-$v-$t.tar.xz"
want=$(curl -fsSL -A curl/8 "https://static.rust-lang.org/dist/rust-std-$v-$t.tar.xz.sha256" | cut -d' ' -f1)
[ "$(shasum -a 256 "$f" | cut -d' ' -f1)" = "$want" ] || { echo "checksum of $f is wrong" >&2; exit 1; }
tar -xf "$f" -C toolchain/dl
cp -R "toolchain/dl/rust-std-$v-$t/rust-std-$t/lib" toolchain/sysroot/
echo "$v" > toolchain/sysroot/version
