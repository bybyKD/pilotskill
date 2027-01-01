#!/usr/bin/env python3
"""Check release archive contents and checksums without building for each OS."""
import hashlib
import importlib.util
from pathlib import Path
import tarfile
import tempfile
import unittest
import zipfile

spec = importlib.util.spec_from_file_location("package_release", Path(__file__).with_name("package-release.py"))
module = importlib.util.module_from_spec(spec)
spec.loader.exec_module(module)


class PackageTests(unittest.TestCase):
    def test_supported_platforms(self):
        with tempfile.TemporaryDirectory() as tmp:
            root = Path(tmp)
            binary = root / "binary"
            binary.write_bytes(b"fixture")
            for system, arch, name in [
                ("windows", "amd64", "pilotskill.exe"),
                ("linux", "x86_64", "pilotskill"),
                ("darwin", "arm64", "pilotskill"),
            ]:
                archive = module.package(binary, root / system, system, arch, "test")
                checksum = archive.with_suffix(archive.suffix + ".sha256").read_text()
                self.assertEqual(checksum.split()[0], hashlib.sha256(archive.read_bytes()).hexdigest())
                if system == "windows":
                    with zipfile.ZipFile(archive) as z:
                        self.assertEqual(z.read(name), b"fixture")
                        self.assertIn("LICENSE", z.namelist())
                else:
                    with tarfile.open(archive) as tar:
                        self.assertEqual(tar.extractfile(name).read(), b"fixture")
                with self.assertRaises(ValueError):
                    module.package(binary, root / system, system, arch, "test")

    def test_unsupported_platform(self):
        with tempfile.TemporaryDirectory() as tmp:
            with self.assertRaises(ValueError):
                module.package(Path(tmp) / "binary", Path(tmp), "windows", "arm64", "test")


if __name__ == "__main__":
    unittest.main()
