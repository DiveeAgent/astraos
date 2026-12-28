#!/bin/sh
# Does an installed astraOS of before become this one? OLD.iso, which runs on
# FreeTNU, is installed on an empty disk; what NEW.tnuup would do there is done,
# with NEW.iso from here; then the disk has to start, with Linux in it.
#
#     tools/trymove.sh OLD.iso NEW.iso NEW.tnuup PICTURES [--bios]
#
# Needs what tools/tryiso.py needs, and to be root for a while (sudo): qemu-nbd.
set -eu
old=$1 iso=$2 up=$3 pic=$4 how=${5:-}; here=$(cd "$(dirname "$0")" && pwd); d=$(mktemp -d); m=$d/root; mkdir -p "$m" "$d/web" "$pic"
end() { sudo umount -R "$m" 2>/dev/null || true; sudo qemu-nbd -d /dev/nbd0 >/dev/null 2>&1 || true; [ -z "${web:-}" ] || kill "$web" 2>/dev/null || true; rm -f "$d/disk"; }
trap end EXIT
python3 "$here/tryiso.py" "$old" "$pic/before" --keep "$d/disk" $how
sudo modprobe nbd max_part=8; sudo qemu-nbd -c /dev/nbd0 -f raw "$d/disk"; sudo partprobe /dev/nbd0 2>/dev/null || true; sleep 2; sudo mount /dev/nbd0p3 "$m"; grep VERSION_ID "$m/etc/os-release"
for x in dev proc sys; do sudo mount --bind /$x "$m/$x"; done; sudo mkdir -p "$m/run"; sudo mount -t tmpfs none "$m/run"
sudo tar xzf "$up" -C "$m" --strip-components=1 system; w=$m/System/Library/Astra/move/what; sed -i.old '/^from=/d' "$w" 2>/dev/null || sudo sed -i '/^from=/d' "$w"; echo "from=http://127.0.0.1:6799" | sudo tee -a "$w" >/dev/null
ln -s "$(realpath "$iso")" "$d/web/$(basename "$iso")"; (cd "$d/web" && exec python3 -m http.server 6799 --bind 127.0.0.1 >/dev/null 2>&1) & web=$!; sleep 1
# (it stops the program that called it when something is wrong: a number nobody has)
sudo mkdir -p "$m/home/somebody"; echo "what I wrote" | sudo tee "$m/home/somebody/letter.txt" >/dev/null; sudo chroot "$m" /System/Core/astra-move 4194303 | grep -v '^@' ; ls -la "$m/.astra-next"
sync; sudo umount -R "$m"; sudo qemu-nbd -d /dev/nbd0 >/dev/null; sleep 1
python3 "$here/tryiso.py" "$d/disk" "$pic/after" --disk $how
sudo qemu-nbd -c /dev/nbd0 -f raw "$d/disk"; sleep 2; sudo mount /dev/nbd0p3 "$m"; cat "$m/etc/debian_version"; grep VERSION_ID "$m/etc/os-release"; grep -q '^ID=astraos\|^ID_LIKE=.*debian' "$m/etc/os-release"; [ "$(sudo cat "$m/home/somebody/letter.txt")" = "what I wrote" ]; [ -d "$m/.astra-old/sbin" ]; [ ! -e "$m/.astra-next" ]; echo "it is the new one, with what was there"
