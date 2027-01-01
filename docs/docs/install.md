# Installation

## Supported downloads

The pinned beta includes Apple Silicon macOS and x86-64 Linux archives. Other platforms can build from source with a stable Rust toolchain and Cargo.

## One-line installation

Review [install.sh](../install.sh) before running it if you want to inspect the script. It downloads a release archive over HTTPS, verifies a pinned SHA-256 and creates `~/.local/bin/pilotskill` without changing Codex settings.

~~~sh
curl -fsSL https://bybykd.github.io/pilotskill/install.sh | sh
~~~

The script does not edit your shell profile or use sudo. To upgrade an official beta 1 or beta 2 binary, run

~~~sh
curl -fsSL https://bybykd.github.io/pilotskill/install.sh | sh -s -- --upgrade
~~~

The installer verifies the old binary against known release hashes and preserves a backup under `~/.local/bin/.pilotskill-backup.*`. Unknown binaries and symlinks are left untouched. Codex settings remain unchanged. If you connected Codex previously, review `pilotskill update` before applying its approval hash.

## Make the command available

For the current shell only

~~~sh
export PATH="$HOME/.local/bin:$PATH"
pilotskill --version
pilotskill demo
~~~

To keep the PATH change, add the export to your own shell configuration after reviewing it.

## Build from source

~~~sh
git clone https://github.com/bybyKD/pilotskill.git
cd pilotskill
cargo build --release --locked
./target/release/pilotskill demo
~~~

The first build may download Rust dependencies. Use the built binary directly or install it into a directory on your PATH.

## Verify a manual download

Download the archive and matching checksum from [GitHub Releases](https://github.com/bybyKD/pilotskill/releases). Verify the filename for your platform before extracting.

~~~sh
ARCHIVE=pilotskill-0.1.0-beta.4-darwin-arm64.tar.gz
shasum -a 256 -c "$ARCHIVE.sha256"
tar -xzf "$ARCHIVE"
./pilotskill demo
~~~

Checksums detect corruption. The one-line installer also pins the expected archive digest in its source.
