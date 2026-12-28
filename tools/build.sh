#!/bin/sh
# Build for the system: static programs for x86_64 (v2: every computer since
# about 2009) or, with ASTRA_ARCH=aarch64, for 64-bit ARM. tools/build.sh [cargo
# arguments]; the results are in target/x86_64-unknown-linux-musl/release (or
# target/aarch64-unknown-linux-musl/release).
#
# The desktop alone is linked to the system's C library (that of Debian), because
# it looks for the driver of the graphics card while it runs: tools/build.sh desktop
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
    # (on a computer with Linux and the same processor; what it needs of the C
    # library has to be no newer than that of Debian 13: 2.41)
    export "CARGO_TARGET_$(echo "$A" | tr a-z A-Z)_UNKNOWN_LINUX_GNU_RUSTFLAGS=-C target-cpu=$cpu"
    exec cargo build --release --locked --target "$A-unknown-linux-gnu" -p sysboard
fi
[ "$#" -gt 0 ] || set -- -p lyra -p astrad
# (a program that lies beside this workspace: MANIFEST=path/Cargo.toml)
[ -z "$MANIFEST" ] || set -- --manifest-path "$MANIFEST" --target-dir target "$@"
exec cargo build --release --offline --target "$T" "$@"
