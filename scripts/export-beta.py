#!/usr/bin/env python3
"""Export the reviewed Git index without private history or internal audit files."""
import argparse
from pathlib import Path
import re
import subprocess
import tempfile

ROOT = Path(__file__).resolve().parents[1]
FILES = {
    ".gitignore", ".gitattributes", "build.rs", "Cargo.toml", "Cargo.lock", "rust-toolchain.toml", "README.md",
    "LICENSE", "SECURITY.md", "CONTRIBUTING.md", "BENCHMARKS.md",
    "docs/CLI.md", "docs/INSTALLATION.md", "docs/INTEGRATION.md", "docs/ROUTING.md",
    "docs/TOKEN_TOOLS.md", "docs/CONTEXT_REVIEW.md", "docs/MODEL_ROUTING_RESEARCH.md",
    "docs/RELEASING.md", "docs/MANAGER.md",
}
PREFIXES = ("web/", "marketplace/", "bundles/", "src/", "tests/", "fixtures/", "scripts/", "assets/", ".github/",
            "docs/reports/")
PATTERNS = [
    re.compile(rb"/(?:Users|home)/[A-Za-z0-9_.-]+"),
    re.compile(rb"(?:gh[pousr]_[A-Za-z0-9]{30,}|github_pat_[A-Za-z0-9_]{30,})"),
    re.compile(rb"\bsk-[A-Za-z0-9_-]{24,}"),
    re.compile(rb"-----BEGIN (?:RSA |EC |OPENSSH )?PRIVATE KEY-----"),
]


def export(output):
    output = output.resolve()
    if output.exists() or output.is_relative_to(ROOT) or not output.parent.is_dir():
        raise ValueError("Choose a new directory outside the repository, with an existing parent")
    entries = subprocess.check_output(["git", "ls-files", "--stage", "-z"], cwd=ROOT)
    with tempfile.TemporaryDirectory(prefix=".skillpilot-export-", dir=output.parent) as tmp:
        staging = Path(tmp) / "snapshot"
        staging.mkdir()
        count = 0
        for entry in entries.split(b"\0"):
            if not entry:
                continue
            metadata, raw_path = entry.split(b"\t", 1)
            mode, _, stage = metadata.decode().split()
            path = raw_path.decode("utf-8")
            if path not in FILES and not path.startswith(PREFIXES):
                continue
            if mode not in ("100644", "100755") or stage != "0":
                raise ValueError(f"Unsupported index entry: {path}")
            data = subprocess.check_output(["git", "show", f":{path}"], cwd=ROOT)
            if any(pattern.search(data) for pattern in PATTERNS):
                raise ValueError(f"Potential private data in {path}; review before export")
            dest = staging / path
            dest.parent.mkdir(parents=True, exist_ok=True)
            dest.write_bytes(data)
            if mode == "100755":
                dest.chmod(0o755)
            count += 1
        if not (staging / "LICENSE").is_file() or not (staging / "README.md").is_file():
            raise ValueError("Stage the beta files before exporting")
        staging.rename(output)
    return count


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--output", required=True, type=Path)
    args = parser.parse_args()
    try:
        count = export(args.output)
    except (ValueError, subprocess.CalledProcessError) as error:
        raise SystemExit(str(error)) from error
    print(f"Exported {count} files. Review the snapshot before publishing.")


if __name__ == "__main__":
    main()
