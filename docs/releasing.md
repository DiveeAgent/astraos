# Making a version known

Computers with astraOS look at `https://github.com/tnuproject/astraos/releases/latest/download/stable.manifest`. It names the newest version, its files and their sums. They believe it only if `stable.manifest.sig` was made with the key whose public half is `assets/release/astraos.pub`, so a stolen GitHub account cannot give anything to anybody.

1. Set the version in `Cargo.toml` (`27.1.0` is shown as 27.1) and write what is new into `docs/releases/27.1.txt`.
2. Run `python3 tools/licences.py` if a library or a package has changed.
3. Commit, tag and push:

   ```sh
   git tag v27.1 && git push origin main v27.1
   ```

4. GitHub builds everything, starts it once in a virtual machine and leaves a draft of the release with the ISO, the bundle for updates and their sums. Look at the pictures of the run.
5. On the computer that has `keys/astraos-ota.key`:

   ```sh
   tools/sign.sh 27.1
   ```

   It fetches the bundle and checks it, compares the sum of the image with the one that GitHub counted, signs the manifest and publishes the draft. From then on computers offer the update.

With the secret `ASTRA_OTA_KEY` in the repository the runner does step 5 by itself. That is more comfortable, and less safe: whoever can push a tag can then update every computer.

**Keep a copy of both keys in a safe place.** Without `astraos-ota.key` no computer can be brought up to date any more.
