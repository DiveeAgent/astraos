#!/bin/sh
# Build for the system: static programs for x86_64 (v2: every computer since
# about 2009) or, with ASTRA_ARCH=aarch64, for 64-bit ARM. tools/build.sh [cargo
# arguments]; the results are in target/x86_64-unknown-linux-musl/release (or
# target/aarch64-unknown-linux-musl/release).
#
# The desktop alone is linked to the system's C library, because it looks for
# the driver of the graphics card while it runs: tools/build.sh desktop
set -e
cd "$(dirname "$0")/.."
A=${ASTRA_ARCH:-x86_64}; T=$A-unknown-linux-musl
case $A in x86_64) cpu=x86-64-v2 S=;; aarch64) cpu=generic S=-aarch64;; *) echo "ASTRA_ARCH=$A?" >&2; exit 1;; esac
sh tools/toolchain.sh
lld=$(ls "$(rustc --print sysroot)"/lib/rustlib/*/bin/rust-lld | head -1)
flags="--sysroot $PWD/toolchain/sysroot -C linker=$lld -C linker-flavor=ld.lld -C link-self-contained=yes -C target-cpu=${CPU:-$cpu}"
use() { export "CARGO_TARGET_$(echo "$T" | tr a-z- A-Z_)_RUSTFLAGS=$flags $*"; }
use -C relocation-model=static
# (names of functions stay, so that a report says where it happened)
export CARGO_PROFILE_RELEASE_DEBUG=0 CARGO_PROFILE_RELEASE_STRIP=debuginfo
if [ "$1" = desktop ]; then
    # (the two libraries come from the packages musl and libgcc of the system)
    from=${LIBS:-build/libs$S}; [ -d "$from" ] || from=build/image$S/root
    mkdir -p "toolchain/link$S"; cp "$from/lib/ld-musl-$A.so.1" "toolchain/link$S/libc.so"; cp "$from/usr/lib/libgcc_s.so.1" "toolchain/link$S/libgcc_s.so"
    use -C target-feature=-crt-static -L "native=$PWD/toolchain/link$S" -C "link-arg=--dynamic-linker=/lib/ld-musl-$A.so.1"
    cargo build --release --offline --target "$T" --target-dir target/desktop -p sysboard
    mkdir -p "target/$T/release"; exec cp "target/desktop/$T/release/sysboard" "target/$T/release/sysboard"
fi
[ "$#" -gt 0 ] || set -- -p lyra -p astrad
# (a program that lies beside this workspace: MANIFEST=path/Cargo.toml)
[ -z "$MANIFEST" ] || set -- --manifest-path "$MANIFEST" --target-dir target "$@"
exec cargo build --release --offline --target "$T" "$@"
