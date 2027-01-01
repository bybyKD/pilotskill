#!/usr/bin/env python3
"""Generate the pinned Windows installer from a verified release archive."""
import argparse
import hashlib
from pathlib import Path
import re
import tomllib
import zipfile

ROOT = Path(__file__).resolve().parents[1]


def verified(archive):
    checksum = archive.with_suffix(archive.suffix + ".sha256").read_text().split()
    digest = hashlib.sha256(archive.read_bytes()).hexdigest()
    if len(checksum) != 2 or checksum[0] != digest or checksum[1] != archive.name:
        raise ValueError(f"Invalid checksum for {archive.name}")
    with zipfile.ZipFile(archive) as zip_file:
        entries = [e for e in zip_file.infolist() if e.filename == "pilotskill.exe"]
        if len(entries) != 1 or not 0 < entries[0].file_size <= 209715200:
            raise ValueError("Invalid executable in archive")
        binary_hash = hashlib.sha256(zip_file.read(entries[0])).hexdigest()
    return digest, binary_hash


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--archive", type=Path, required=True)
    parser.add_argument("--previous-archive", type=Path, action="append", default=[])
    parser.add_argument("--output", type=Path, default=ROOT / "docs/install.ps1")
    args = parser.parse_args()
    version = tomllib.loads((ROOT / "Cargo.toml").read_text())["package"]["version"]
    if args.archive.name != f"pilotskill-{version}-windows-x86_64.zip":
        raise ValueError("Archive name does not match the current version")
    digest, _ = verified(args.archive)
    old_hashes = []
    for archive in args.previous_archive:
        if not re.fullmatch(r"pilotskill-[0-9A-Za-z.-]+-windows-x86_64\.zip", archive.name):
            raise ValueError("Invalid previous archive name")
        old_hashes.append(verified(archive)[1])
    template = (ROOT / "scripts/install-windows.template.ps1").read_text()
    result = (template.replace("__VERSION__", version).replace("__SHA256__", digest)
              .replace("__PREVIOUS_BINARY_HASHES__", ", ".join(f"'{h}'" for h in old_hashes)))
    args.output.write_text(result)
    print(args.output)


if __name__ == "__main__":
    main()
