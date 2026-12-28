# Making a version known

Computers with astraOS look at `https://github.com/tnuproject/astraos/releases/latest/download/linux.manifest`. It names the newest version, its files and their sums; `linux-aarch64.manifest` does the same for 64-bit ARM. They believe it only if `linux.manifest.sig` was made with the key whose public half is `assets/release/astraos.pub`, so a stolen GitHub account cannot give anything to anybody.

1. Set the version in `Cargo.toml` (`27.2.0` is shown as 27.2) and write what is new into `docs/releases/27.2.txt`.
2. Run `python3 tools/licences.py` if a library or a package has changed.
3. Commit, tag and push:

   ```sh
   git tag v27.2 && git push origin main v27.2
   ```

   A tag that is out stays where it is. When something is added to a version after its tag, and before it came out, the next tag has a number at its end: `v27.2-2`. The version stays 27.2, and in step 5 it is `tools/sign.sh 27.2-2`.
4. GitHub builds everything for both kinds of processors, installs it in virtual machines and leaves a draft of the release with the two ISOs, the bundles for updates and their sums. Look at the pictures of the run.
5. On the computer that has `keys/astraos-ota.key`:

   ```sh
   tools/sign.sh 27.2
   ```

   It fetches the bundles and checks them, compares the sums of the images with those that GitHub counted, signs the manifests and publishes the draft. From then on computers offer the update.

## Two kinds of bundles

- `astraOS-VERSION.astraup` is for computers with astraOS on Linux (27.1 and later): our package for Debian, and others of ours that have changed. `astra-update` (`crates/update`) checks its signature, remembers the system as it is in `/.astra-old`, installs the packages with apt, and lets apt bring the rest from Debian. `astra-update rollback` brings the version of before back with the next restart; it is kept for two weeks.
- `astraOS-VERSION.tnuup` is for astraOS 27.0 to 27.0.9, whose kernel was FreeTNU. They ask for `stable.manifest`. The bundle is small: its program (`crates/move`) fetches the ISO, puts it on the disk and tells the boot loader to start Linux, which makes the computer the new version (`crates/init/src/early.rs`) and keeps what was there in the same way. **Every version needs this one too**, as long as there are such computers.

## The mirror

Large files come faster from the mirror in `assets/mirror.txt`, a [Zipline](https://github.com/diced/zipline) server. When a version is published, `.github/workflows/mirror.yml` puts its bundles and its two images there with `tools/cdn.py`. For that the repository needs the secret `CDN_TOKEN`: the token of the account on that server, which its owner copies there and pastes into *Settings › Secrets and variables › Actions*. Without the secret nothing is sent, and everything comes from GitHub. An older version is sent by hand: *Actions › mirror › Run workflow*.

Nobody has to trust the mirror. What is new is asked at GitHub only. A computer takes the bundle from the mirror if it has one of the length that was signed, goes on from GitHub at the same place if the mirror stops or is slow, compares the sum with the signed one, and fetches everything again from GitHub if it is another. The website sends people to the image on the mirror once it is there, and back to GitHub when it is not.

## Signing on the runner

With the secret `ASTRA_OTA_KEY` in the repository the runner does step 5 by itself. That is more comfortable, and less safe: whoever can push a tag can then update every computer.

**Keep a copy of both keys in a safe place.** Without `astraos-ota.key` no computer can be brought up to date any more.
