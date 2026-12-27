# Publishing a version

## Once

1. **The key of the updates.** `node tools/release-list.mjs key ~/cuebrook-release.pem`. It writes the public half in `crates/cuebrook-library/release.pub`, that is committed. Keep the file in two safe places, out of
   the repository, and put its text in the secret `CUEBROOK_RELEASE_KEY` of GitHub. Until there is a key, the app does not update itself and says so.
2. **The certificates**, when there are any. Without them the installers are made in the same way, and the systems warn who opens them.

| Secret | What it is |
|---|---|
| `APPLE_CERTIFICATE`, `APPLE_CERTIFICATE_PASSWORD` | A "Developer ID Application" certificate, as a `.p12` in base64 |
| `APPLE_SIGNING_IDENTITY` | Its name |
| `APPLE_ID`, `APPLE_PASSWORD`, `APPLE_TEAM_ID` | An account of a developer, with a password only for this, to notarise |
| `WINDOWS_CERTIFICATE`, `WINDOWS_CERTIFICATE_PASSWORD` | A certificate to sign code, as a `.pfx` in base64 |

## Each time

1. The version in `Cargo.toml`, `tauri.conf.json` and both `package.json`, and the section of the `CHANGELOG`.
2. Wait for the checks to be green on the three systems.
3. `git tag vX.Y.Z` and push it. The workflow builds, signs what it can, installs, opens, updates and removes each installer, and leaves everything in a draft, with `SHA256SUMS` and the signed list.
4. Read the draft, and publish it.
5. Put the `stable.json` of the draft in `releases/` and push it. **From that moment every copy knows.** It comes after the files are public, because it says where they are.

To take a version back, publish another one with a larger number. The app refuses an older list.

## A component between two versions

`tools/pack-components.sh` makes the packages of the programs that are built. Put them beside the installers of the last version and make the list again with that same version: the app is the same, and the components are
newer.

## The full installation

For computers without internet, `tools/full-package.mjs` makes a folder with the installer and the models already chosen: transcription, translation, speakers and review, some 6.7 GB. It is more than a release of GitHub takes in one
file, so it is not published: who needs it makes it, and takes it in a disk.

```bash
node tools/full-package.mjs /Volumes/Disk/Cuebrook --installer Cuebrook_1.0.0_x64-setup.exe
```

The first run finds the folder `cuebrook-models` beside the app, in the downloads or in a disk that is plugged in. On a Mac the person points at it. Each file is checked with the same checksum of a download.
