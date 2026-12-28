#!/bin/sh
# The style for programs made with Qt, for the Qt 5 and 6 of Debian: runs in a
# debian:trixie of its own, the results are in build/qt/{qt5,qt6}/libqastra.so
# (build/qt-aarch64 on ARM).
set -e
cd "$(dirname "$0")/../.."; case $(uname -m) in x86_64) o=build/qt;; *) o=build/qt-aarch64;; esac
apt-get update -q >/dev/null; DEBIAN_FRONTEND=noninteractive apt-get install -yq --no-install-recommends g++ pkg-config qtbase5-dev qt6-base-dev >/dev/null
for v in 5 6; do
	h=$(ls -d /usr/lib/qt$v/bin/moc /usr/lib/qt$v/libexec/moc 2>/dev/null | head -1); m=$(command -v "$h" || echo /usr/lib/qt$v/libexec/moc); [ $v = 5 ] && l=Qt5Widgets || l=Qt6Widgets; mkdir -p $o/qt$v
	(cd tools/qt; "$m" $(pkg-config --cflags-only-I $l) astra.cpp -o /tmp/astra.moc); [ $v = 5 ] && s=c++14 || s=c++17
	g++ -shared -fPIC -O2 -s -std=$s -DQT_PLUGIN -DQT_NO_DEBUG -I/tmp $(pkg-config --cflags $l) tools/qt/astra.cpp -o $o/qt$v/libqastra.so $(pkg-config --libs $l); ls -la $o/qt$v
done
