#!/usr/bin/env python3
"""Offline tests for the one-line installer using isolated homes and fake downloads."""
import hashlib
import io
import os
from pathlib import Path
import re
import subprocess
import tarfile
import tempfile
import unittest

ROOT = Path(__file__).resolve().parents[1]


class InstallerTests(unittest.TestCase):
    def setUp(self):
        self.temp = tempfile.TemporaryDirectory()
        self.addCleanup(self.temp.cleanup)
        self.root = Path(self.temp.name)
        self.home = self.root / "home"
        self.home.mkdir()
        (self.home / ".codex").mkdir()
        (self.home / ".codex/config.toml").write_text("keep = true\n")
        self.tools = self.root / "tools"
        self.tools.mkdir()
        self.archive = self.root / "fixture.tar.gz"
        with tarfile.open(self.archive, "w:gz") as tar:
            data = b"#!/bin/sh\necho PilotSkill fixture\n"
            item = tarfile.TarInfo("pilotskill")
            item.size, item.mode = len(data), 0o755
            tar.addfile(item, io.BytesIO(data))
        digest = hashlib.sha256(self.archive.read_bytes()).hexdigest()
        source = (ROOT / "docs/install.sh").read_text()
        hashes = re.findall(r"expected='([0-9a-f]{64})'", source)
        self.assertEqual(len(hashes), 2)
        self.script = self.root / "install.sh"
        self.script.write_text(re.sub(r"expected='[0-9a-f]{64}'", f"expected='{digest}'", source))
        for name, content in {
            "uname": '#!/bin/sh\ncase "$1" in -s) echo "${FAKE_OS:-Linux}";; -m) echo "${FAKE_ARCH:-x86_64}";; esac\n',
            "curl": '#!/bin/sh\n[ "${FAIL_DOWNLOAD:-0}" = 0 ] || exit 22\nwhile [ "$#" -gt 0 ]; do\n  if [ "$1" = --output ]; then cp "$FIXTURE_ARCHIVE" "$2"; exit; fi\n  shift\ndone\nexit 1\n',
        }.items():
            path = self.tools / name
            path.write_text(content)
            path.chmod(0o755)
        self.env = dict(os.environ, HOME=str(self.home), PATH=str(self.tools)+os.pathsep+os.environ["PATH"],
                        FIXTURE_ARCHIVE=str(self.archive), TMPDIR=str(self.root))

    def run_install(self, *args, **overrides):
        return subprocess.run(["sh", str(self.script), *args], env=dict(self.env, **overrides),
                              text=True, capture_output=True)

    def test_install_is_idempotent_and_leaves_codex_alone(self):
        result = self.run_install()
        self.assertEqual(result.returncode, 0, result.stderr)
        binary = self.home / ".local/bin/pilotskill"
        self.assertTrue(os.access(binary, os.X_OK))
        self.assertEqual((self.home / ".codex/config.toml").read_text(), "keep = true\n")
        self.assertIn("already installed", self.run_install().stdout)

    def test_macos_selection(self):
        result = self.run_install(FAKE_OS="Darwin", FAKE_ARCH="arm64")
        self.assertEqual(result.returncode, 0, result.stderr)
        self.assertIn("darwin-arm64", result.stdout)

    def test_bad_checksum_and_failed_download_do_not_install(self):
        self.archive.write_bytes(b"tampered")
        self.assertIn("Checksum mismatch", self.run_install().stderr)
        self.assertNotEqual(self.run_install(FAIL_DOWNLOAD="1").returncode, 0)
        self.assertFalse((self.home / ".local").exists())

    def test_upgrade_verifies_and_backs_up_known_binary(self):
        old = b"#!/bin/sh\necho old PilotSkill\n"
        binary = self.home / ".local/bin/pilotskill"
        binary.parent.mkdir(parents=True)
        binary.write_bytes(old)
        binary.chmod(0o755)
        old_hash = hashlib.sha256(old).hexdigest()
        source = self.script.read_text().replace(
            "561b5041a341d5e06ea0f8e1d75e2062c5dea210883b5b88604386ccfe05a0c9", old_hash)
        self.script.write_text(source)
        self.assertNotEqual(self.run_install().returncode, 0)
        self.assertEqual(binary.read_bytes(), old)
        result = self.run_install("--upgrade")
        self.assertEqual(result.returncode, 0, result.stderr)
        backups = list(binary.parent.glob(".pilotskill-backup.*/pilotskill"))
        self.assertEqual(len(backups), 1)
        self.assertEqual(backups[0].read_bytes(), old)
        self.assertTrue(os.access(backups[0], os.X_OK))
        self.assertNotEqual(binary.read_bytes(), old)
        self.assertIn("already installed", self.run_install("--upgrade").stdout)
        self.assertFalse((binary.parent / ".pilotskill-install-lock").exists())
        self.assertEqual((self.home / ".codex/config.toml").read_text(), "keep = true\n")

    def test_upgrade_refuses_unknown_files_and_active_lock(self):
        binary = self.home / ".local/bin/pilotskill"
        binary.parent.mkdir(parents=True)
        binary.write_text("unrelated")
        result = self.run_install("--upgrade")
        self.assertNotEqual(result.returncode, 0)
        self.assertIn("does not match", result.stderr)
        self.assertEqual(binary.read_text(), "unrelated")
        lock = binary.parent / ".pilotskill-install-lock"
        lock.mkdir()
        self.assertNotEqual(self.run_install("--upgrade").returncode, 0)
        self.assertTrue(lock.is_dir())
        self.assertNotEqual(self.run_install("--unknown").returncode, 0)

    def test_unsupported_platform_and_existing_files_are_preserved(self):
        self.assertNotEqual(self.run_install(FAKE_ARCH="aarch64").returncode, 0)
        binary = self.home / ".local/bin/pilotskill"
        binary.parent.mkdir(parents=True)
        binary.write_text("keep")
        self.assertNotEqual(self.run_install().returncode, 0)
        self.assertEqual(binary.read_text(), "keep")
        binary.unlink()
        binary.symlink_to(self.home / "missing")
        self.assertNotEqual(self.run_install().returncode, 0)
        self.assertTrue(binary.is_symlink())


if __name__ == "__main__":
    unittest.main()
