#!/bin/sh
# Can what the Market has from Debian be installed on this image? In a copy of
# the system out of FILE.iso, by the program that does it on a computer.
#
#     tools/trypacks.sh FILE.iso [NAME...]        (as root; NAME as "pack" in assets/linux/packs.json)
#
# The driver of NVIDIA is not among them: it needs the card, and somebody who
# accepts its licence.
set -eu
iso=$1; shift; [ $# -gt 0 ] || set -- steam wine printing; d=$(mktemp -d); r=$d/r; mkdir -p "$d/iso" "$d/low" "$d/up" "$r"
end() { umount -R "$r" 2>/dev/null || true; umount "$d/up" "$d/low" "$d/iso" 2>/dev/null || true; }
trap end EXIT
mount -o loop,ro "$iso" "$d/iso"; mount -o loop,ro "$(find "$d/iso" -name '*.sqfs' | head -1)" "$d/low"; mount -t tmpfs -o size=9g none "$d/up"; mkdir "$d/up/u" "$d/up/w"; mount -t overlay -o "lowerdir=$d/low,upperdir=$d/up/u,workdir=$d/up/w" none "$r"
for x in dev proc sys; do mount --bind /$x "$r/$x"; done; mount -t tmpfs none "$r/run"; rm -f "$r/etc/resolv.conf"; cp /etc/resolv.conf "$r/etc/resolv.conf"
bad=0; chroot "$r" apt-get update -q | tail -3
for n in "$@"; do
    if chroot "$r" /System/Core/astrad do app.get "{\"name\":\"$n\"}" > "$d/out" 2>&1; then echo "$n: installed"; else echo "$n: it cannot be installed"; tail -5 "$d/out"; tail -40 "$r/var/log/apt/term.log" 2>/dev/null || true; bad=1; fi
done
chroot "$r" dpkg --audit; chroot "$r" dpkg-query -W -f '${db:Status-Abbrev} ${Package} ${Version} ${Architecture}\n' | grep -E ' (steam|wine|cups|sane-utils|protontnu|libgl1-mesa-dri|libc6) |^[^i]|^i[^i]' || true
if [ -e "$r/usr/share/steam/compatibilitytools.d/protontnu" ]; then ls "$r/usr/share/steam/compatibilitytools.d/protontnu" | head; head -c 1500 "$r/usr/share/steam/compatibilitytools.d/protontnu/compatibilitytool.vdf"; fi
exit $bad
