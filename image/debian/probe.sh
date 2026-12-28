#!/bin/sh
# Only to find out: do NVIDIA's own drivers build for our kernel?
set -e; export DEBIAN_FRONTEND=noninteractive
apt-get update -q >/dev/null; apt-get install -yq --no-install-recommends ca-certificates curl >/dev/null; sh /w/image/debian/sources.sh / ; apt-get update -q | tail -1
k=$(apt-cache depends linux-image-amd64 | sed -n 's/.*Depends: linux-image-//p' | head -1); echo "kernel $k"
apt-get install -y --no-install-recommends "linux-headers-$k" dkms gcc make kmod pkg-config libc6-dev xz-utils zstd file > /tmp/i 2>&1 || tail -20 /tmp/i; grep -i "need to get\|additional" /tmp/i
for v in "580.196.11 proprietary" "620.73.04 open"; do set -- $v
    curl -fsSL -A "curl/8 (generic)" -o /tmp/nv.run "https://download.nvidia.com/XFree86/Linux-x86_64/$1/NVIDIA-Linux-x86_64-$1.run"; sha256sum /tmp/nv.run
    s=$(date +%s); sh /tmp/nv.run --silent --no-questions --ui=none --dkms --kernel-module-type="$2" --kernel-name="$k" --no-x-check --no-nouveau-check --no-systemd --no-rebuild-initramfs --skip-module-load --install-compat32-libs --compat32-libdir=/usr/lib/i386-linux-gnu || { tail -60 /var/log/nvidia-installer.log; find /var/lib/dkms -name make.log -exec grep -m 20 -i "error" {} +; }
    echo "$1: $(( $(date +%s) - s )) s"; dkms status; find /lib/modules -name 'nvidia*.ko*' | head; ls /usr/lib/x86_64-linux-gnu | grep -c nvidia; nvidia-uninstall --silent >/dev/null 2>&1 || true
done
