#!/bin/sh
# Where packages come from: sources.sh ROOT ARCH. Debian 13, and from its
# backports only the kernel, the graphics and the firmware.
set -e
r=$1; mkdir -p "$r/etc/apt/sources.list.d" "$r/etc/apt/preferences.d" "$r/etc/apt/apt.conf.d"; rm -f "$r/etc/apt/sources.list"
cat > "$r/etc/apt/sources.list.d/debian.sources" <<'S'
Types: deb
URIs: http://deb.debian.org/debian
Suites: trixie trixie-updates trixie-backports
Components: main contrib non-free non-free-firmware
Signed-By: /usr/share/keyrings/debian-archive-keyring.gpg

Types: deb
URIs: http://security.debian.org/debian-security
Suites: trixie-security
Components: main contrib non-free non-free-firmware
Signed-By: /usr/share/keyrings/debian-archive-keyring.gpg
S
cat > "$r/etc/apt/preferences.d/astra" <<'S'
Explanation: the newest kernel, graphics and firmware that Debian 13 has
Package: src:linux src:linux-signed-amd64 src:linux-signed-arm64 src:linux-base src:firmware-nonfree src:firmware-free src:firmware-sof src:mesa src:libdrm src:nvidia-graphics-drivers src:nvidia-settings src:nvidia-modprobe src:nvidia-persistenced src:nvidia-xconfig src:intel-microcode src:amd64-microcode src:wireless-regdb
Pin: release n=trixie-backports
Pin-Priority: 600

Explanation: our own init starts the system
Package: systemd-sysv sysvinit-core
Pin: release *
Pin-Priority: -1
S
