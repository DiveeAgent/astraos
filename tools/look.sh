#!/bin/sh
# The desktop without a screen: it follows a script and takes pictures. This is how
# we look at it on a computer that has another system (macOS too).
#     tools/look.sh [SCRIPT] [FOLDER]         SIZE=1440x900 SCALE=1.5
# A line of the script is one of: set KEY VALUE, open APP, until APP, page NAME (of
# Settings), move X Y, click X Y, rclick X Y, drag X Y X Y, wheel DY, type TEXT, key
# KEYS, panel control|notes|spot|pad|mission|miria, lock, wait S, real S, shot NAME.
# Everything lies in build/look; your own files are not touched.
set -e
cd "$(dirname "$0")/.."; d=$PWD/build/look; mkdir -p "$d/home"
cargo build -q --release -p sysboard -p lyra -p apkg
[ -d build/apps ] || tools/apps.sh build/apps build/stub.key
export ASTRA_APPS=$PWD/build/apps ASTRA_CONFIG=$d/conf ASTRA_SOCKET=$d/astra.sock ASTRA_RUN=$PWD/target/release/astra-run
HOME=$d/home exec target/release/sysboard --script "${1:-tools/look.txt}" --out "${2:-build/look}" --size "${SIZE:-1440x900}" --scale "${SCALE:-1.5}"
