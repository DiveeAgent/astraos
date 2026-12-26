#!/bin/bash
# tools/apps.sh OUT KEY [app...]: packs the apps of the system (all of them, or those named).
# What people get, in the image and in the Market, is signed with keys/astraos-apps.key:
# an app with another key does not take the place of the one that is there.
# They all have the version of the system that they belong to.
set -e; cd "$(dirname "$0")/.."; version=$(sed -n 's/^version = "\([0-9.]*\)"$/\1/p' Cargo.toml | head -1 | sed 's/^\([0-9]*\.[0-9]*\)\.0$/\1/'); out=$1; key=$2; shift 2; tool=${APKG:-target/release/apkg}; mkdir -p "$out"; l=("$@"); [ ${#l[@]} = 0 ] && l=($(cd apps && ls))
for a in "${l[@]}"; do n=$(python3 -c 'import json,sys; print(json.load(open(sys.argv[1]))["name"])' "apps/$a/app.json"); "$tool" pack "apps/$a" -k "$key" -o "$out/$n.apkg" --system "$version" > /dev/null || { echo "$a: not packed"; bad=1; }; done; exit ${bad:-0}
