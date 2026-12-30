# Creating a Release

All parts of DSOT are released together and have the same version. Publishing one GitHub Release named `vX.Y.Z` builds everything below.

> [!IMPORTANT]
> **Never create and push release tags manually.**
>
> Do **not** run `git tag ...` followed by `git push origin <tag>` (or `git push --tags`).
>
> Always publish through GitHub Releases (`gh release create` or the web interface of GitHub), targeting `main`. GitHub then creates the tag and starts the release workflows. A tag that is pushed by itself starts nothing and has no page with a changelog.

---

## Release Matrix

| Artifact | Files or image | Workflow | Signed |
| :--- | :--- | :--- | :--- |
| **Web interface** | `dsot-web-vX.Y.Z.zip`, downloaded by `dsot web install` | `release.yml` | No |
| **CLI** | `dsot-vX.Y.Z-linux-x86_64.tar.gz`, `-linux-aarch64.tar.gz`, `-macos-aarch64.tar.gz`, `-windows-x86_64.zip` | `release.yml` | No |
| **Desktop app** | `dsot-desktop-vX.Y.Z-linux-x86_64.deb` and `.AppImage`, `-macos-aarch64.dmg`, `-windows-x86_64.msi` and `-windows-x86_64-setup.exe` | `release.yml` | macOS and Windows, once their secrets are set |
| **Updates of the desktop app** | `latest.json`, `-macos-aarch64.app.tar.gz`, and a `.sig` file for it, the `.AppImage`, the `.msi` and the `-setup.exe` | `release.yml` | Always |
| **Android app** | `dsot-vX.Y.Z-android.apk` (`arm64-v8a` and `armeabi-v7a`) | `release.yml` | Always |
| **Docker image** | `ghcr.io/davidblkx/dsot` for `linux/amd64` and `linux/arm64`: `X.Y.Z`, `X.Y`, `sha-<short>` | `release-docker.yml` | No |

- Every file but `latest.json` and the `.sig` files has a `.sha256` file next to it.
- Installed desktop apps read `latest.json` of the newest release to find updates. It is attached last, once all desktop builds are done.
- Pushes to `main` that change the server also publish the image, as `latest` and `sha-<short>`.
- The Linux files are built on Ubuntu 24.04 and need glibc 2.39 or later (Debian 13, Ubuntu 24.04, Fedora 40). On older systems, use the Docker image.
- There are no builds for Macs with Intel processors.

---

## One-Time Setup: Signing

Create keys and certificates **outside the repository** and never commit them. `gh secret set NAME` asks for the value, so that it does not end up in the history of your shell.

### Android (required)

Android only installs an update that is signed with the same key as the installed app. **If the key is lost, everyone has to uninstall the app, and loses its data, before they can install a new version.** Without the four secrets, the Android part of a release fails.

1. Create the keystore. `keytool` asks for one password, which protects both the keystore and the key:

   ```bash
   keytool -genkeypair -keystore dsot-release.jks -alias dsot \
     -keyalg RSA -keysize 4096 -validity 10000 -dname "CN=DSOT"
   ```

2. Back up `dsot-release.jks` and its password in two safe places, such as a password manager and an offline disk. Publishing on F-Droid or IzzyOnDroid later needs the same key.
3. Add the secrets:

   ```bash
   base64 -w0 dsot-release.jks | gh secret set ANDROID_KEYSTORE_BASE64
   gh secret set ANDROID_KEYSTORE_PASSWORD
   gh secret set ANDROID_KEY_ALIAS      # dsot
   gh secret set ANDROID_KEY_PASSWORD   # the same password
   ```

### Updates of the desktop app (required)

Installed apps only accept an update that is signed with the key whose public half is in `apps/desktop/src-tauri/tauri.conf.json` (`plugins.updater.pubkey`). This has nothing to do with the certificates of Apple and Windows below. Without the key, the desktop part of a release fails. **If the key is lost, installed apps can never update themselves again**: everyone has to download a version with a new key by hand.

1. The key was created with this command, which is only needed again for a new key. Its public half then has to replace the one in `tauri.conf.json`:

   ```bash
   npm --prefix apps/desktop exec tauri -- signer generate -w ~/.tauri/dsot.key
   ```

2. Back up `~/.tauri/dsot.key` and its password in two safe places, like the Android keystore.
3. Add the secrets:

   ```bash
   gh secret set TAURI_SIGNING_PRIVATE_KEY < ~/.tauri/dsot.key
   gh secret set TAURI_SIGNING_PRIVATE_KEY_PASSWORD   # only if the key has a password
   ```

The workflow also fails if the secret does not belong to the public key. Installers that you build yourself need the key too, unless you use `nu scripts/build-debug.nu desktop --bundle`.

### macOS (optional)

Without any of these secrets, the workflow shows a warning and the app only gets an ad-hoc signature: users have to allow it under System Settings → Privacy & Security. With only some of them, the build fails.

This needs a paid membership of the [Apple Developer Program](https://developer.apple.com/programs/).

1. Create a **Developer ID Application** certificate and export it with its private key from Keychain Access as a `.p12` file with a password.
2. Create an [app-specific password](https://support.apple.com/102654) for your Apple Account, which is used for the notarization.
3. Add the secrets:

   ```bash
   base64 -i certificate.p12 | gh secret set APPLE_CERTIFICATE
   gh secret set APPLE_CERTIFICATE_PASSWORD   # of the .p12 file
   gh secret set APPLE_SIGNING_IDENTITY       # Developer ID Application: <NAME> (<TEAM ID>)
   gh secret set APPLE_ID                     # the email address of the account
   gh secret set APPLE_PASSWORD               # the app-specific password
   gh secret set APPLE_TEAM_ID
   ```

`security find-identity -v -p codesigning` prints the signing identity.

### Windows (optional)

Without these secrets, the workflow shows a warning and the installers are not signed: SmartScreen warns whoever opens them. With only one of them, the build fails.

```bash
base64 -w0 certificate.pfx | gh secret set WINDOWS_CERTIFICATE
gh secret set WINDOWS_CERTIFICATE_PASSWORD
```

> [!NOTE]
> This needs an Authenticode certificate that can be exported as a `.pfx` file. Since June 2023, publicly trusted certificates are only issued on hardware or in cloud services, which do not allow that. To use such a certificate, set [`bundle.windows.signCommand`](https://v2.tauri.app/distribute/sign/windows/) to the tool of its service and change the *Import the Windows certificate* step.

### GitHub

- Do not turn on [immutable releases](https://docs.github.com/en/code-security/supply-chain-security/understanding-your-software-supply-chain/immutable-releases) for the repository: the files are attached after a release is published.
- While the repository is private, only people with access can download the files, and neither `dsot web install` nor the updates of the desktop app work. The package `ghcr.io/davidblkx/dsot` has its own visibility, in its settings on GitHub.

---

## Step 1 — Verify that `main` is ready

Everything that belongs to the release is merged, and your working tree is clean and up to date:

```bash
git checkout main
git pull --ff-only origin main
git status
```

## Step 2 — Bump the version

Replace `X.Y.Z` with the new [SemVer](https://semver.org) version. The first release (`0.1.0`, `versionCode` 1) needs no bump.

1. `Cargo.toml`: `[workspace.package].version`.
2. `apps/web/package.json`: `npm --prefix apps/web version X.Y.Z --no-git-tag-version` also changes its lock file.
3. `apps/desktop/src-tauri/tauri.conf.json`: `version`.
4. `apps/android/app/build.gradle.kts`: `versionName`, and **add 1 to `versionCode`**. Phones refuse an update whose `versionCode` is not higher.
5. Update both lock files, which contain the version too. Releases are built with `--locked` and fail if you forget this:

   ```bash
   cargo update --workspace
   cargo update --workspace --manifest-path apps/desktop/src-tauri/Cargo.toml
   ```

6. Check the result, as the release workflows do:

   ```bash
   scripts/check-release-version.sh vX.Y.Z
   ```

## Step 3 — Run the checks

```bash
cargo fmt --all --check
cargo clippy --workspace --all-targets -- -D warnings
cargo test --workspace
(cd apps/web && npm ci && npm run check && npm run test && npm run build)
cargo clippy --locked --manifest-path apps/desktop/src-tauri/Cargo.toml --all-targets -- -D warnings
cargo test --locked --manifest-path apps/desktop/src-tauri/Cargo.toml
(cd apps/android && ./gradlew :app:testDebugUnitTest :app:lintDebug)
```

Release builds of the Android app are shrunk, which can break code that is only used from native code or by reflection. After changes to `crates/ffi`, the dependencies or `proguard-rules.pro`, try one on a phone. Any key will do for this:

```bash
cd apps/android
DSOT_KEYSTORE_PATH=... DSOT_KEYSTORE_PASSWORD=... DSOT_KEY_ALIAS=... DSOT_KEY_PASSWORD=... \
  ./gradlew :app:assembleRelease -Pdsot.abis=arm64-v8a
adb install app/build/outputs/apk/release/app-release.apk
```

## Step 4 — Commit and push the version bump (no tags)

```bash
git add Cargo.toml Cargo.lock apps/web/package.json apps/web/package-lock.json \
  apps/desktop/src-tauri/tauri.conf.json apps/desktop/src-tauri/Cargo.lock \
  apps/android/app/build.gradle.kts
git commit -m "vX.Y.Z: <short release summary>"
git push origin main
```

Wait until **CI** and **Android CI** pass on `main`.

## Step 5 — Publish the GitHub Release

**Option A — GitHub CLI**

```bash
gh release create vX.Y.Z --target main --title "vX.Y.Z" --notes "<changes since the previous release>"
```

`--notes-file <path>` and `--generate-notes` work as well.

**Option B — GitHub web interface**

1. Open <https://github.com/Davidblkx/dsot/releases/new>.
2. Click **Choose a tag**, enter `vX.Y.Z`, and select **Create new tag: vX.Y.Z on publish**.
3. Set **Target** to `main`, the title to `vX.Y.Z`, and write the release notes.
4. Click **Publish release**. Saving a draft starts nothing.

## Step 6 — Verify the release

1. The workflows **Release** and **Release Docker Image** passed: `gh run list --event release`. Look for warnings about missing signatures.
2. All files are there: 12 with a checksum each, 4 `.sig` files and `latest.json`: `gh release view vX.Y.Z --json assets --jq '.assets[].name'`.
3. `latest.json` has the new version and four platforms (`linux-x86_64`, `darwin-aarch64`, `windows-x86_64` and `windows-x86_64-msi`):

   ```bash
   curl -fsSL https://github.com/Davidblkx/dsot/releases/latest/download/latest.json |
     jq '.version, (.platforms | keys)'
   ```

4. A desktop app with the previous version offers the update and installs it. Versions up to 0.2.0 cannot do this yet.
5. The image has both platforms: `docker buildx imagetools inspect ghcr.io/davidblkx/dsot:X.Y.Z`.
6. Install the APK over the previous version on a phone: this proves that it was signed with the right key.

If something failed for a reason outside the code, such as a missing secret, fix that and run it again for the same tag. Files that are already attached are replaced:

```bash
gh run rerun <RUN_ID> --failed                 # only what failed
gh workflow run release.yml -f tag=vX.Y.Z      # everything but the image
gh workflow run release-docker.yml --ref vX.Y.Z
```

Tags up to `v0.2.0` cannot be built again with the current workflow, as they do not have the scripts for updates.

If the code has to change, release a new patch version. Do not move a published tag.

---

## Local Debug Builds

To try a change you do not need a release. With [Nushell](https://www.nushell.sh):

```bash
nu scripts/build-debug.nu cli
nu scripts/build-debug.nu web                               # also the zip for `dsot web install --file`
nu scripts/build-debug.nu desktop                           # --bundle also makes installers
nu scripts/build-debug.nu android --install                 # for a connected phone (arm64-v8a)
nu scripts/build-debug.nu android --abis x86_64 --install   # for an emulator
nu scripts/build-debug.nu all
```

It says which tool is missing and prints where the results are. Debug and release builds of the Android app have different signatures, so one cannot replace the other without uninstalling it first.

---

## If `gh` or the GitHub API Is Unavailable (Agent Rule)

An AI agent or contributor without an authenticated `gh` or a token for the GitHub API:

1. **Never falls back to `git tag` + `git push origin <tag>`.**
2. Completes the preparation (steps 1 to 4), committing and pushing only if the maintainer asked for it.
3. Stops and asks the maintainer to publish the release, with:
   - the exact tag (`vX.Y.Z`), the target branch (`main`) and the commit
   - the title and release notes, ready to paste
   - the exact `gh release create` command and the link <https://github.com/Davidblkx/dsot/releases/new>

---

## Common Mistakes

- **Pushing a tag by hand**: nothing is built, and the release is missing from the Releases page.
- **Forgetting `versionCode`**: phones refuse to install the update.
- **Forgetting a lock file**: builds with `--locked` fail after the release is already public.
- **Losing the Android keystore or the key for desktop updates**: nobody can update these apps any more without installing them again.
