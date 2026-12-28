#!/bin/sh
# Only to find out: does the set of packages fit together, how large is it, does NVIDIA's driver build?
set -e; export DEBIAN_FRONTEND=noninteractive; a=$(dpkg --print-architecture)
apt-get update -q >/dev/null; apt-get install -yq --no-install-recommends ca-certificates >/dev/null; sh /w/image/debian/sources.sh / ; apt-get update -q | tail -3
l=$(sed -n "s/#.*//; s/^$a: //p; /^[a-z0-9]*: /!p" /w/image/debian/packages.txt | sort -u | tr '\n' ' ')
for p in $l; do apt-cache show "$p" >/dev/null 2>&1 || echo "NOT THERE: $p"; done
apt-get install -s --no-install-recommends $l > /tmp/plan 2>&1 || { tail -40 /tmp/plan; exit 1; }
grep -c ^Inst /tmp/plan; echo "systemd?"; grep '^Inst .*systemd' /tmp/plan || true; grep '^Remv' /tmp/plan || true
grep -E '^Inst (linux-image|mesa-vulkan|firmware-iwl|libdrm2|firefox|elogind|network-manager )' /tmp/plan
apt-get install -y --no-install-recommends --print-uris $l | tail -4; apt-get install --no-install-recommends -s $l | grep -i "newly\|space" || true
apt-get install -y --no-install-recommends --download-only $l | grep -i "need to get\|additional disk"
if [ "$a" = amd64 ]; then
    k=$(apt-cache depends linux-image-amd64 | sed -n 's/.*Depends: linux-image-//p' | head -1); echo "kernel $k"
    apt-get install -yq --no-install-recommends "linux-headers-$k" nvidia-driver nvidia-kernel-dkms > /tmp/nv 2>&1 || { tail -60 /tmp/nv; cat /var/lib/dkms/nvidia*/*/build/make.log | tail -40; }
    dkms status; grep -i "additional disk\|need to get" /tmp/nv; ls -la /lib/modules/*/updates/dkms/ || true
    apt-get install -s --no-install-recommends elogind nvidia-driver steam-installer cups sane-utils wine 2>&1 | grep -i "systemd\|^Remv\|E:" || true
fi
