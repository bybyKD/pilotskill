#!/usr/bin/env python3
"""Package a locally built native PilotSkill binary and its checksum."""
import argparse
import hashlib
from pathlib import Path
import platform
import tarfile
import tomllib

ROOT = Path(__file__).resolve().parents[1]


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--binary", required=True, type=Path)
    parser.add_argument("--output", type=Path, default=Path("dist"))
    args = parser.parse_args()
    binary = args.binary.resolve(strict=True)
    version = tomllib.loads((ROOT / "Cargo.toml").read_text())["package"]["version"]
    system, arch = platform.system().lower(), platform.machine().lower()
    if system not in ("darwin", "linux"):
        raise SystemExit("Packaging currently supports macOS and Linux")
    args.output.mkdir(parents=True, exist_ok=True)
    archive = args.output / f"pilotskill-{version}-{system}-{arch}.tar.gz"
    if archive.exists() or archive.with_suffix(archive.suffix + ".sha256").exists():
        raise SystemExit("Refusing to overwrite an existing artifact")
    with tarfile.open(archive, "w:gz") as tar:
        for path, name in ((binary, "pilotskill"), (ROOT / "LICENSE", "LICENSE"),
                           (ROOT / "README.md", "README.md"),
                           (ROOT / "bundles/README.md", "THIRD_PARTY.md"),
                           (ROOT / "bundles/catalog.json", "third-party-licenses/catalog.json"),
                           (ROOT / "bundles/skills/tdd/LICENSE.upstream", "third-party-licenses/matt-pocock.txt"),
                           (ROOT / "bundles/skills/ponytail/LICENSE.upstream", "third-party-licenses/ponytail.txt"),
                           (ROOT / "bundles/skills/playwright/LICENSE.txt", "third-party-licenses/apache-2.0.txt"),
                           (ROOT / "bundles/skills/playwright/NOTICE.txt", "third-party-licenses/playwright-notice.txt")):
            tar.add(path, arcname=name, recursive=False)
    digest = hashlib.sha256(archive.read_bytes()).hexdigest()
    archive.with_suffix(archive.suffix + ".sha256").write_text(f"{digest}  {archive.name}\n")
    print(archive)


if __name__ == "__main__":
    main()
