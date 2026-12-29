#!/bin/sh
# Builds the engine of MeChat for the processors that phones have, and puts it
# where the app looks for it. Needs rustup and the NDK (ANDROID_NDK_HOME).
set -e
cd "$(dirname "$0")/engine"; N=$(ls -d "$ANDROID_NDK_HOME"/toolchains/llvm/prebuilt/*/bin | head -1); OUT=../mechat/src/main/jniLibs
for x in ${1:-aarch64 armv7 x86_64}; do
  case $x in
    aarch64) t=aarch64-linux-android; c=aarch64-linux-android26; d=arm64-v8a ;;
    armv7) t=armv7-linux-androideabi; c=armv7a-linux-androideabi26; d=armeabi-v7a ;;
    x86_64) t=x86_64-linux-android; c=x86_64-linux-android26; d=x86_64 ;;
  esac
  u=$(echo $t | tr - _); U=$(echo $u | tr a-z A-Z)
  export "CC_$u=$N/$c-clang" "AR_$u=$N/llvm-ar" "CARGO_TARGET_${U}_LINKER=$N/$c-clang"
  # (phones with pages of 16 KB want it laid out for them)
  RUSTFLAGS="-C link-arg=-Wl,-z,max-page-size=16384" cargo build --release --locked --lib --target $t
  mkdir -p $OUT/$d; cp target/$t/release/libmechat.so $OUT/$d/
done
