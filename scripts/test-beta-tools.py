#!/usr/bin/env python3
"""Offline checks for the beta packaging and export helpers."""
import hashlib
import importlib.util
from pathlib import Path
import subprocess
import sys
import tarfile
import tempfile
import unittest

ROOT = Path(__file__).resolve().parents[1]
spec = importlib.util.spec_from_file_location("export_beta", ROOT / "scripts/export-beta.py")
export_beta = importlib.util.module_from_spec(spec)
spec.loader.exec_module(export_beta)


class BetaToolsTests(unittest.TestCase):
    def test_package_contains_binary_and_checksum_and_refuses_overwrite(self):
        with tempfile.TemporaryDirectory() as directory:
            root = Path(directory)
            binary = root / "pilotskill"
            binary.write_text("#!/bin/sh\necho demo\n")
            binary.chmod(0o755)
            cmd = [sys.executable, str(ROOT / "scripts/package-release.py"),
                   "--binary", str(binary), "--output", str(root / "out")]
            subprocess.run(cmd, check=True, capture_output=True)
            archive, = (root / "out").glob("*.tar.gz")
            checksum = archive.with_suffix(archive.suffix + ".sha256").read_text().split()[0]
            self.assertEqual(hashlib.sha256(archive.read_bytes()).hexdigest(), checksum)
            with tarfile.open(archive) as tar:
                self.assertEqual(set(tar.getnames()), {
                    "pilotskill", "LICENSE", "README.md", "THIRD_PARTY.md",
                    "third-party-licenses/catalog.json", "third-party-licenses/matt-pocock.txt",
                    "third-party-licenses/ponytail.txt", "third-party-licenses/apache-2.0.txt",
                    "third-party-licenses/playwright-notice.txt",
                })
                self.assertTrue(tar.getmember("pilotskill").mode & 0o111)
            self.assertNotEqual(subprocess.run(cmd, capture_output=True).returncode, 0)

    def test_export_rejects_existing_and_repository_paths(self):
        with tempfile.TemporaryDirectory() as directory:
            for target in (Path(directory), ROOT / "new-public-export"):
                with self.assertRaises(ValueError):
                    export_beta.export(target)

    def test_private_patterns_are_detected(self):
        for sample in (b"/Us" + b"ers/example", b"gh" + b"p_" + b"a" * 35,
                       b"sk" + b"-" + b"a" * 30):
            self.assertTrue(any(pattern.search(sample) for pattern in export_beta.PATTERNS))


if __name__ == "__main__":
    unittest.main()
