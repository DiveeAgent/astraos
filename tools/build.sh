#!/bin/sh
# Build for the system: static programs for x86_64 (v2: every computer since
# about 2009). tools/build.sh [cargo arguments]; the results are in
# target/x86_64-unknown-linux-musl/release.
#
# The desktop alone is linked to the system's C library, because it looks for
# the driver of the graphics card while it runs: tools/build.sh desktop
set -e
cd "$(dirname "$0")/.."
sh tools/toolchain.sh
lld=$(ls "$(rustc --print sysroot)"/lib/rustlib/*/bin/rust-lld | head -1)
export CARGO_TARGET_X86_64_UNKNOWN_LINUX_MUSL_RUSTFLAGS="--sysroot $PWD/toolchain/sysroot -C linker=$lld -C linker-flavor=ld.lld -C link-self-contained=yes -C target-cpu=${CPU:-x86-64-v2} -C relocation-model=static"
# (names of functions stay, so that a report says where it happened)
export CARGO_PROFILE_RELEASE_DEBUG=0 CARGO_PROFILE_RELEASE_STRIP=debuginfo
if [ "$1" = desktop ]; then
    # (the two libraries come from the packages musl and libgcc of the system)
    from=${LIBS:-build/libs}; [ -d "$from" ] || from=build/image/root
    mkdir -p toolchain/link; cp "$from/lib/ld-musl-x86_64.so.1" toolchain/link/libc.so; cp "$from/usr/lib/libgcc_s.so.1" toolchain/link/libgcc_s.so
    export CARGO_TARGET_X86_64_UNKNOWN_LINUX_MUSL_RUSTFLAGS="--sysroot $PWD/toolchain/sysroot -C linker=$lld -C linker-flavor=ld.lld -C link-self-contained=yes -C target-cpu=${CPU:-x86-64-v2} -C target-feature=-crt-static -L native=$PWD/toolchain/link -C link-arg=--dynamic-linker=/lib/ld-musl-x86_64.so.1"
    cargo build --release --offline --target x86_64-unknown-linux-musl --target-dir target/desktop -p sysboard
    mkdir -p target/x86_64-unknown-linux-musl/release; exec cp target/desktop/x86_64-unknown-linux-musl/release/sysboard target/x86_64-unknown-linux-musl/release/sysboard
fi
[ "$#" -gt 0 ] || set -- -p lyra -p astrad
# (a program that lies beside this workspace: MANIFEST=path/Cargo.toml)
[ -z "$MANIFEST" ] || set -- --manifest-path "$MANIFEST" --target-dir target "$@"
exec cargo build --release --offline --target x86_64-unknown-linux-musl "$@"
