#!/usr/bin/env python3
"""Compare Cargo.lock with a local RustSec advisory-db tar.gz snapshot.

Conservative subset of Cargo version requirements. Unsupported expressions and
prereleases are reported for manual review. Does not download or execute code.
Requires Python 3.11+.
"""
import argparse
import hashlib
import json
import re
import tarfile
import tomllib


def version(value):
    match = re.fullmatch(r"(\d+)\.(\d+)\.(\d+)(?:\+[A-Za-z0-9.-]+)?", value)
    return tuple(map(int, match.groups())) if match else None


def matches_term(installed, term):
    match = re.fullmatch(r"\s*(>=|<=|>|<|=|\^)?\s*(\d+\.\d+\.\d+)\s*", term)
    if not match:
        return None
    op, raw = match.groups()
    base = version(raw)
    if op == ">=":
        return installed >= base
    if op == "<=":
        return installed <= base
    if op == ">":
        return installed > base
    if op == "<":
        return installed < base
    if op == "=":
        return installed == base
    major, minor, patch = base
    upper = (major + 1, 0, 0) if major else (
        (0, minor + 1, 0) if minor else (0, 0, patch + 1)
    )
    return base <= installed < upper


def matches_requirement(installed, requirement):
    terms = [matches_term(installed, term) for term in requirement.split(",")]
    if False in terms:
        return False
    return None if None in terms else True


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--lock", default="Cargo.lock")
    parser.add_argument("--database", required=True)
    args = parser.parse_args()
    with open(args.lock, "rb") as file:
        lock_bytes = file.read()
    packages = {}
    for package in tomllib.loads(lock_bytes.decode())["package"]:
        if package.get("source", "").startswith("registry+"):
            packages.setdefault(package["name"], []).append(package["version"])
    with open(args.database, "rb") as file:
        archive_hash = hashlib.file_digest(file, "sha256").hexdigest()
    findings = []
    with tarfile.open(args.database, "r:gz") as archive:
        commit = archive.pax_headers.get("comment")
        for member in archive.getmembers():
            parts = member.name.split("/")
            if (len(parts) != 4 or parts[1] != "crates" or parts[2] not in packages
                    or not parts[3].startswith("RUSTSEC-") or not parts[3].endswith(".md")):
                continue
            if not member.isfile() or member.size > 1_000_000:
                raise ValueError("Unexpected advisory archive member")
            content = archive.extractfile(member).read().decode()
            data = tomllib.loads(content.split("```toml", 1)[1].split("```", 1)[0])
            advisory = data["advisory"]
            if advisory.get("withdrawn"):
                continue
            requirements = data.get("versions", {})
            for raw_version in packages[parts[2]]:
                installed = version(raw_version)
                tests = [
                    matches_requirement(installed, requirement) if installed else None
                    for key in ("patched", "unaffected")
                    for requirement in requirements.get(key, [])
                ]
                if True in tests:
                    status = "outside_affected_range"
                elif None in tests:
                    status = "manual_review"
                else:
                    status = "potentially_affected"
                findings.append({
                    "id": advisory["id"], "package": parts[2], "version": raw_version,
                    "status": status, "informational": advisory.get("informational"),
                })
    findings.sort(key=lambda item: (item["package"], item["id"], item["version"]))
    report = {
        "format_version": 1, "database_commit": commit, "database_sha256": archive_hash,
        "lock_sha256": hashlib.sha256(lock_bytes).hexdigest(),
        "registry_packages": sum(map(len, packages.values())),
        "findings": findings,
    }
    print(json.dumps(report, indent=2))
    return int(any(f["status"] != "outside_affected_range" for f in findings))


if __name__ == "__main__":
    raise SystemExit(main())
