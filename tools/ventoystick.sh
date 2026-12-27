#!/bin/sh
# Makes a stick with Ventoy and puts an ISO on it, as many people do it.
#   tools/ventoystick.sh FILE.iso STICK.img     (Linux, with sudo; for the runners of GitHub)
# The menu of Ventoy chooses the ISO by itself after three seconds.
set -eu
iso="$1"; out="$2"; n=$(basename "$iso"); d=$(mktemp -d)
gh release download --repo ventoy/Ventoy -p '*-linux.tar.gz' -p 'sha256.txt' -D "$d"
(cd "$d"; sha256sum -c --ignore-missing sha256.txt; tar xf ventoy-*-linux.tar.gz)
v=$(dirname "$(find "$d" -name Ventoy2Disk.sh | head -1)")
rm -f "$out"; truncate -s 8G "$out"; l=$(sudo losetup -fP --show "$(realpath "$out")"); m="$d/m"; mkdir "$m"
(cd "$v"; printf 'y\ny\n' | sudo bash ./Ventoy2Disk.sh -I "$l"); sudo partprobe "$l" || true; sleep 2; lsblk -f "$l"
sudo mount "${l}p1" "$m"; sudo cp "$iso" "$m/"; sudo mkdir -p "$m/ventoy"
printf '{ "control": [ { "VTOY_MENU_TIMEOUT": "3" }, { "VTOY_DEFAULT_IMAGE": "/%s" }, { "VTOY_SECONDARY_TIMEOUT": "3" } ] }' "$n" | sudo tee "$m/ventoy/ventoy.json"; echo
sudo umount "$m"; sudo losetup -d "$l"; rm -rf "$d"
