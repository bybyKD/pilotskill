#!/bin/sh
# Install the pinned PilotSkill release without changing Codex settings or PATH.
set -eu
version='0.1.0-beta.1'
base='https://github.com/bybyKD/pilotskill/releases/download/v0.1.0-beta.1'
fail() { printf 'PilotSkill: %s\n' "$*" >&2; exit 1; }

case "$(uname -s):$(uname -m)" in
  Darwin:arm64)
    platform='darwin-arm64'
    expected='a504b7fecdda96afbffb4e0b84c59fc8231433c16430392bfafc290fd56a9c0e' ;;
  Linux:x86_64)
    platform='linux-x86_64'
    expected='4dc43de6843cfa673fa5a64ce447f5fa24360031ad3efe26e0f6932107a42b12' ;;
  *) fail 'This beta supports Apple Silicon macOS and x86-64 Linux.' ;;
esac

for tool in curl tar mktemp; do
  command -v "$tool" >/dev/null 2>&1 || fail "Required command missing: $tool"
done
if command -v sha256sum >/dev/null 2>&1; then
  hash_tool=sha256sum
elif command -v shasum >/dev/null 2>&1; then
  hash_tool=shasum
else
  fail 'sha256sum or shasum is required.'
fi
[ -n "${HOME:-}" ] || fail 'HOME is not set.'
bin="$HOME/.local/bin"
dest="$bin/pilotskill"
[ ! -L "$dest" ] || fail "Refusing to replace a symbolic link: $dest"
tmp=$(mktemp -d "${TMPDIR:-/tmp}/pilotskill.XXXXXXXX") || fail 'Cannot create temporary directory.'
staged=''
cleanup() {
  [ -z "$staged" ] || rm -f "$staged"
  rm -rf "$tmp"
}
trap cleanup 0
trap 'exit 1' HUP INT TERM
archive="pilotskill-${version}-${platform}.tar.gz"
printf 'Downloading PilotSkill %s for %s...\n' "$version" "$platform"
curl --fail --location --silent --show-error --proto '=https' --proto-redir '=https' --tlsv1.2 \
  "$base/$archive" --output "$tmp/$archive" || fail 'Download failed.'
if [ "$hash_tool" = sha256sum ]; then
  actual=$(sha256sum "$tmp/$archive")
else
  actual=$(shasum -a 256 "$tmp/$archive")
fi
actual=${actual%% *}
[ "$actual" = "$expected" ] || fail 'Checksum mismatch. Nothing was installed.'
# Stream only the named binary. The archive is verified against the pinned hash.
tar -xOzf "$tmp/$archive" pilotskill > "$tmp/pilotskill" || fail 'Cannot read the binary.'
[ -s "$tmp/pilotskill" ] || fail 'The archive contains no binary.'
if [ -e "$dest" ]; then
  if [ -f "$dest" ] && cmp -s "$tmp/pilotskill" "$dest"; then
    printf 'PilotSkill is already installed at %s\n' "$dest"
    exit 0
  fi
  fail "A different file already exists at $dest. Move it aside before installing."
fi
mkdir -p "$bin"
staged=$(mktemp "$bin/.pilotskill.XXXXXXXX") || fail 'Cannot stage the binary.'
cat "$tmp/pilotskill" > "$staged"
chmod 755 "$staged"
# A hard link creates the destination atomically and never overwrites an existing file.
ln "$staged" "$dest" || fail "Cannot create $dest without overwriting an existing file."
printf 'Installed PilotSkill to %s\n' "$dest"
case ":$PATH:" in
  *":$bin:"*) printf 'Try: pilotskill demo\n' ;;
  *) printf 'Add %s to your PATH to run pilotskill, or run: "%s" demo\n' "$bin" "$dest" ;;
esac
printf 'Codex settings were left unchanged.\n'
