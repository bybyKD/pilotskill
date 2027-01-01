#!/usr/bin/env python3
"""Package a locally built native PilotSkill binary and its checksum."""
import argparse
import hashlib
from pathlib import Path
import platform
import tarfile
import tomllib
import zipfile

ROOT = Path(__file__).resolve().parents[1]


def package(binary, output, system, arch, version):
    arch = {"amd64": "x86_64", "aarch64": "arm64"}.get(arch, arch)
    if (system, arch) not in (("darwin", "arm64"), ("linux", "x86_64"), ("windows", "x86_64")):
        raise ValueError("Unsupported release platform")
    output.mkdir(parents=True, exist_ok=True)
    extension = ".zip" if system == "windows" else ".tar.gz"
    archive = output / f"pilotskill-{version}-{system}-{arch}{extension}"
    checksum = archive.with_suffix(archive.suffix + ".sha256")
    if archive.exists() or checksum.exists():
        raise ValueError("Refusing to overwrite an existing artifact")
    files = [
        (binary, "pilotskill.exe" if system == "windows" else "pilotskill"),
        (ROOT / "LICENSE", "LICENSE"), (ROOT / "README.md", "README.md"),
        (ROOT / "bundles/README.md", "THIRD_PARTY.md"),
        (ROOT / "bundles/catalog.json", "third-party-licenses/catalog.json"),
        (ROOT / "bundles/skills/tdd/LICENSE.upstream", "third-party-licenses/matt-pocock.txt"),
        (ROOT / "bundles/skills/ponytail/LICENSE.upstream", "third-party-licenses/ponytail.txt"),
        (ROOT / "bundles/skills/playwright/LICENSE.txt", "third-party-licenses/apache-2.0.txt"),
        (ROOT / "bundles/skills/playwright/NOTICE.txt", "third-party-licenses/playwright-notice.txt"),
    ]
    if system == "windows":
        with zipfile.ZipFile(archive, "x", compression=zipfile.ZIP_DEFLATED) as zip_file:
            for path, name in files:
                zip_file.write(path, name)
    else:
        with tarfile.open(archive, "x:gz") as tar:
            for path, name in files:
                tar.add(path, arcname=name, recursive=False)
    digest = hashlib.sha256(archive.read_bytes()).hexdigest()
    checksum.write_text(f"{digest}  {archive.name}\n")
    return archive


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--binary", required=True, type=Path)
    parser.add_argument("--output", type=Path, default=Path("dist"))
    args = parser.parse_args()
    version = tomllib.loads((ROOT / "Cargo.toml").read_text())["package"]["version"]
    print(package(args.binary.resolve(strict=True), args.output, platform.system().lower(),
                  platform.machine().lower(), version))


if __name__ == "__main__":
    main()
