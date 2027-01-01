#!/bin/sh
# Install the pinned PilotSkill release without changing Codex settings or PATH.
set -eu
version='0.1.0-beta.5'
base='https://github.com/bybyKD/pilotskill/releases/download/v0.1.0-beta.5'
fail() { printf 'PilotSkill: %s\n' "$*" >&2; exit 1; }
upgrade=false
case "${1:-}" in
  '') [ "$#" -eq 0 ] || fail 'Unexpected empty argument.' ;;
  --upgrade) [ "$#" -eq 1 ] || fail 'Unexpected arguments.'; upgrade=true ;;
  --help) printf 'Usage: sh install.sh [--upgrade]\n'; exit 0 ;;
  *) fail 'Usage: sh install.sh [--upgrade]' ;;
esac

case "$(uname -s):$(uname -m)" in
  Darwin:arm64)
    platform='darwin-arm64'
    expected='e577e8307f77c2398d72e1fd612f56464ced9472591253d87dce2e1d856602f3' ;;
  Linux:x86_64)
    platform='linux-x86_64'
    expected='86826cc6230c5fbb456c810a03d9583e501d4e61852092155e5ba6978c74ef66' ;;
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
lock=''
cleanup() {
  [ -z "$staged" ] || rm -f "$staged"
  [ -z "$lock" ] || rmdir "$lock" 2>/dev/null || :
  rm -rf "$tmp"
}
trap cleanup 0
trap 'exit 1' HUP INT TERM
archive="pilotskill-${version}-${platform}.tar.gz"
printf 'Downloading PilotSkill %s for %s...\n' "$version" "$platform"
curl --fail --location --silent --show-error --connect-timeout 20 --max-time 180 --proto '=https' --proto-redir '=https' --tlsv1.2 \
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
checksum() {
  if [ "$hash_tool" = sha256sum ]; then
    sum=$(sha256sum "$1")
  else
    sum=$(shasum -a 256 "$1")
  fi
  printf '%s\n' "${sum%% *}"
}
mkdir -p "$bin"
candidate_lock="$bin/.pilotskill-install-lock"
mkdir "$candidate_lock" 2>/dev/null || fail 'Another installation may be running. Check the installer lock.'
lock="$candidate_lock"
[ ! -L "$dest" ] || fail "Refusing to replace a symbolic link: $dest"
old_hash=''
if [ -e "$dest" ]; then
  [ -f "$dest" ] || fail "Refusing to replace a non-regular file: $dest"
  if cmp -s "$tmp/pilotskill" "$dest"; then
    printf 'PilotSkill is already installed at %s\n' "$dest"
    exit 0
  fi
  [ "$upgrade" = true ] || fail "A different file already exists at $dest. Use --upgrade for a verified older PilotSkill installation."
  old_hash=$(checksum "$dest")
  # Binary hashes extracted from verified official beta 1 through 4 archives.
  case "$platform:$old_hash" in
    darwin-arm64:82e4f5725be968594a823d40a0fa3e28ed787c9b34c1cfcb48c5324393f1ef92|\
    linux-x86_64:f3c61055c3c9eb0817db5d3874340a596998eac999effda8782206d6a9c6d36d|\
    darwin-arm64:0c6df8469642a387efe6617c8d4f46c94407d64c8a1d452495963db6934c7e32|\
    linux-x86_64:bd48f6e2e56ca80195cb51d42151e473815b08e94499fa1d178ca10bcee6d853|\
    darwin-arm64:044afdc6c5e8d10eb01544784fd1c007615218b735d18207b7c3cb700c515376|\
    darwin-arm64:5d7cde21a407aec9283fce58436164ad13a33e1c9932396f956b7a46268070b2|\
    linux-x86_64:561b5041a341d5e06ea0f8e1d75e2062c5dea210883b5b88604386ccfe05a0c9|\
    linux-x86_64:968fdc776baacbbc946cc7c6b850de9b827cc6142e7abcdc8f64a0e1401e8621) ;;
    *) fail 'Existing binary does not match a supported official release. Nothing was replaced.' ;;
  esac
fi
staged=$(mktemp "$bin/.pilotskill.XXXXXXXX") || fail 'Cannot stage the binary.'
cat "$tmp/pilotskill" > "$staged"
chmod 755 "$staged"
if [ -n "$old_hash" ]; then
  backup_dir=$(mktemp -d "$bin/.pilotskill-backup.XXXXXXXX") || fail 'Cannot create backup directory.'
  cp -p "$dest" "$backup_dir/pilotskill" || fail "Cannot back up the existing binary. Backup directory: $backup_dir"
  [ "$(checksum "$backup_dir/pilotskill")" = "$old_hash" ] || fail "Backup verification failed. Inspect $backup_dir"
  printf 'Previous binary backed up to %s/pilotskill\n' "$backup_dir"
  [ ! -L "$dest" ] && [ -f "$dest" ] && [ "$(checksum "$dest")" = "$old_hash" ] || fail 'Existing binary changed during upgrade. Nothing was replaced.'
  mv -f "$staged" "$dest" || fail "Cannot replace binary. Backup: $backup_dir/pilotskill"
  staged=''
else
  # A hard link creates the destination atomically without replacing a file.
  ln "$staged" "$dest" || fail "Cannot create $dest without overwriting an existing file."
fi
printf 'Installed PilotSkill to %s\n' "$dest"
case ":$PATH:" in
  *":$bin:"*) printf 'Try: pilotskill demo\n' ;;
  *) printf 'Add %s to your PATH to run pilotskill, or run: "%s" demo\n' "$bin" "$dest" ;;
esac
printf 'Codex settings were left unchanged.\n'
