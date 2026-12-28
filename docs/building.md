# Building astraOS

`.github/workflows/build.yml` does all of this on a plain Ubuntu machine; it is the reference when something here is unclear.

## Only the desktop

Rust 1.100 is enough, on Linux and macOS. `tools/look.sh` runs the desktop without a screen, follows a small script (`tools/look.txt` is an example) and takes pictures.

```sh
tools/look.sh                                # build/look/*.png
cargo build --release -p lyra                # what runs apps, and the tool that packs them (apkg)
target/release/apkg check apps/notes         # reads an app and tells what is wrong
```

## The whole system

Needs a computer with Linux, Docker, Python 3, Rust, `xorriso`, `zstd` and `musl-tools`, and for the first run `zig`, `cmake` and `ninja`. About 25 GB of room. For 64-bit ARM it has to be a computer with such a processor, and `ASTRA_ARCH=aarch64` goes in front of everything.

1. **Our programs.** Rust's standard library for them is fetched into `toolchain/`; nothing is installed. The desktop alone is linked to the C library of Debian.

   ```sh
   cargo fetch --locked
   cargo build --release -p lyra
   sh tools/miria.sh                 # what Miria thinks and listens with
   docker run --rm -v "$PWD:/w" debian:trixie sh /w/tools/qt/build.sh     # the look of Qt programs
   python3 tools/protontnu.py        # ProtonTNU as a package (only x86_64)
   tools/build.sh -p astrad -p lyra -p guest -p link -p init -p tpkg -p update -p move
   tools/build.sh desktop
   ```

2. **The image.** The version comes from `Cargo.toml`.

   ```sh
   tools/image.sh                    # or: tools/image.sh test
   ```

   Everything that is ours becomes one package, `astraos`. `image/debian/root.sh` lays out Debian 13 with it, and with the packages that `image/debian/packages.txt` names, in a container; that becomes one file, `root.sqfs`, and with the kernel and the boot loader the image `build/image/astraOS-VERSION.iso`. Beside it lie the two bundles for updates. With `test` there is a console for root on the serial line.

   The apps in it are signed with `keys/astraos-apps.key`, or with a key made on the spot when that is missing.

To try it out: any virtual machine with 4 GB of memory and UEFI. `python3 tools/tryiso.py FILE.iso PICTURES` installs an image in one and starts what it has installed.

## How it starts

The boot loader (Limine) shows our picture and starts Linux. The first small system is that of Debian (`initramfs-tools`), with our `astra-init` in it: it goes on with the picture, finds the stick or makes an update the system. Then `astra-init` is the first program. It starts what is in `/System/Library/Astra/services`, and services of other packages that somebody has turned on; `systemctl` and `service` talk to it. `astrad` starts the desktop.

A changed version takes updates only from you: put your own address into `assets/source.txt` and your own public key into `assets/release/astraos.pub` (`astra-release key` makes one), and give it a name of its own.

## The rest

- MyAstra for Android: `python3 phone/pick.py`, then `gradle :app:assembleRelease` in `phone/`.
- Astra Code for macOS, Windows and Linux: `cargo build --release -p stage`, then `tools/code.py`.
- The look of Qt programs (`tools/qt`): `.github/workflows/qt.yml`.
