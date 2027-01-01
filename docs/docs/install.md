# Installation

## Supported downloads

The beta supports Apple Silicon macOS, x86-64 Linux and x86-64 Windows. Other platforms can build from source with a stable Rust toolchain and Cargo.

## Windows installation

Open PowerShell on x86-64 Windows and run

~~~powershell
irm https://bybykd.github.io/pilotskill/install.ps1 | iex
~~~

Review the [PowerShell installer](../install.ps1) first if you prefer. It verifies the pinned ZIP checksum and installs to `%LOCALAPPDATA%\Programs\PilotSkill\bin`. It does not require administrator access or change your PATH or Codex settings.

Run the installed binary directly

~~~powershell
& "$env:LOCALAPPDATA\Programs\PilotSkill\bin\pilotskill.exe" demo
~~~

To use `pilotskill` in the current PowerShell session, add the directory to PATH

~~~powershell
$env:Path = "$env:LOCALAPPDATA\Programs\PilotSkill\bin;$env:Path"
pilotskill --version
~~~

For a permanent PATH entry, add that directory in Windows Environment Variables. The separate PilotSkill Codex configuration installer currently supports macOS and Linux. Some bundled skills contain shell scripts that require a compatible shell.

To replace a verified older Windows installation, save the installer and run it with `-Upgrade`. The installer preserves a backup and refuses unknown binaries.

## macOS and Linux installation

Review [install.sh](../install.sh) before running it if you want to inspect the script. It downloads a release archive over HTTPS, verifies a pinned SHA-256 and creates `~/.local/bin/pilotskill` without changing Codex settings.

~~~sh
curl -fsSL https://bybykd.github.io/pilotskill/install.sh | sh
~~~

The script does not edit your shell profile or use sudo. To upgrade an official beta 1, 2, 3 or 4 binary, run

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

On Windows, verify the ZIP in PowerShell with `Get-FileHash -Algorithm SHA256` and compare the result with the matching `.sha256` file. Extract it with `Expand-Archive`.

~~~sh
ARCHIVE=pilotskill-0.1.0-beta.5-darwin-arm64.tar.gz
shasum -a 256 -c "$ARCHIVE.sha256"
tar -xzf "$ARCHIVE"
./pilotskill demo
~~~

Checksums detect corruption. The one-line installer also pins the expected archive digest in its source.
