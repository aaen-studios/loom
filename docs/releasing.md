# Cutting a release

A release is a tag `vX.Y.Z` on a commit of `main` (docs/updates.md, "Updates and versions"). `release.yml` builds every program from it, signs the manifest with the release key and publishes it, but only once the full run (`full.yml`: every job of `ci.yml` on every platform) is green on that exact commit. Pull requests don't run the full matrix, so this is where the Mac and iPhone apps, Calx on Windows and macOS, and every computer image are checked before people get them.

1. **Notes.** Write `release-notes/X.Y.Z.md` (release-notes/README.md) and merge it to `main`.
2. **The full run.** Start it on `main` and wait for it:

   ```sh
   gh workflow run full.yml --ref main
   gh run watch "$(gh run list --workflow full.yml --branch main --limit 1 --json databaseId -q '.[0].databaseId')"
   ```

   The nightly run at 03:00 (Oslo) counts too, when nothing has merged since. A failed job can be run again with `gh run rerun RUN --failed`.
3. **The tag**, on the commit the green run checked:

   ```sh
   sha="$(gh run list --workflow full.yml --branch main --status success --limit 1 --json headSha -q '.[0].headSha')"
   git fetch origin && git tag -a vX.Y.Z "$sha" -m "loom X.Y.Z" && git push origin vX.Y.Z
   ```

   `release.yml`'s `gate` finds the green run and the release publishes. Tag a commit with no full run and the release runs one itself (`full`), and publishes when it passes; one still running is waited for; one that failed stops the release until it's fixed, or its failed jobs pass when run again, and the release's failed jobs are run again.
4. **Afterwards.** The iPhone app's build for that tag goes to TestFlight's public group, Public Testflight (the link on loom.rip), through Beta App Review, and to App Review by itself, or only to TestFlight while the variable `LOOM_APP_REVIEW` is `off`. Its version is the release's major and minor (0.7 for 0.7.4), so only a new minor release waits for Beta App Review (ios/RELEASING.md, "Versions"). The Docker image and the computer images are pushed by the same release, once the gate has passed.

A dry run of `release.yml` from the Actions tab builds everything and publishes nothing; it doesn't wait for a full run.
