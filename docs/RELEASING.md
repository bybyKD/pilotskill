# Beta release guide

## Build and test

Run the checks in the README on macOS and Linux. The CI workflow runs the same checks on GitHub. The beta artifact workflow is manually triggered and builds native archives for the runner architectures. Download its artifacts from the workflow run after it completes.

To package a local native build

```sh
cargo build --release --locked
python3 scripts/package-release.py --binary target/release/pilotskill --output dist
```

After a reviewed release is published, download the archive matching your operating system and architecture together with its `.sha256` file. Verify it from the download directory, then extract it.

```sh
ARCHIVE=pilotskill-0.1.0-beta.5-darwin-arm64.tar.gz
shasum -a 256 -c "$ARCHIVE.sha256"
tar -xzf "$ARCHIVE"
./pilotskill demo
```

Set `ARCHIVE` to the downloaded filename for your platform. Install the binary into a directory on your PATH if you want to use `pilotskill` from anywhere.

Each archive contains the binary, README, MIT license and third-party license notices. A separate SHA-256 file can verify the downloaded archive. Checksums detect corruption; they do not authenticate a publisher. Use artifacts from a trusted workflow and review the run and source revision.

## One-line installer

The website serves [install.sh](install.sh), which pins the release version and SHA-256 for each supported archive. When publishing a new beta, update the version, release URL and checksums only after verifying the new release assets. Update the supported prior-release binary hashes from verified archives when adding upgrade support. Run `python3 scripts/test-install.py` and test the published command with a disposable home directory.

## Publish a clean snapshot

The development repository contains internal audit material. Keep its history private. Stage the reviewed beta files, then export the index into a new directory outside the repository.

```sh
python3 scripts/export-beta.py --output /path/to/new-beta-directory
```

The exporter includes an explicit set of product files and omits development history and internal audit documents. It checks for several common credential and local-path patterns. Review every exported file and dependency license before publication. Automated scanning cannot prove the absence of private data.

Create a fresh public repository from the reviewed snapshot only after the owner approves publication. Initialize its Git history separately. Review commit author identity before committing. Do not change the visibility of the development repository.

After the public repository exists, build artifacts from its reviewed release commit and publish the approved archives and checksums in a GitHub Release. Record the source revision and supported architecture. This guide does not publish anything automatically.

## Windows installer

The Windows release contains a native x86-64 ZIP and a matching SHA-256 file. Download both from the successful artifact workflow for the exact tagged commit. Generate the pinned installer from the verified archive:

```sh
python3 scripts/render-windows-installer.py --archive pilotskill-0.1.0-beta.5-windows-x86_64.zip
```

For future releases, pass each supported prior Windows archive with `--previous-archive PATH` and its adjacent checksum file. The installer only upgrades recognized binaries and keeps a backup. Publish the release assets before publishing the updated installer. Run the manually triggered Windows release smoke workflow after the website deploys.
