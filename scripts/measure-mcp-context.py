#!/usr/bin/env python3
"""Measure MCP route response sizes locally using disposable synthetic skills."""
import argparse
import json
from pathlib import Path
import subprocess
import tempfile


def measure(binary):
    with tempfile.TemporaryDirectory(prefix="skillpilot-context-") as directory:
        root = Path(directory)
        skills = root / "skills"
        for name in ("diagnosing-bugs", "code-review", "tdd"):
            folder = skills / name
            folder.mkdir(parents=True)
            (folder / "SKILL.md").write_text(
                f"---\nname: {name}\ndescription: Synthetic {name} workflow.\n---\nInstructions.\n"
            )
        command = [str(binary), "--no-default-roots", "--root", str(skills),
                   "--db", str(root / "registry.db"), "--cwd", directory]
        subprocess.run(command + ["scan"], check=True, capture_output=True, timeout=15)
        tasks = ["Diagnose the bug and trace its cause.", "Review the code for correctness.",
                 "Review the code and write regression tests.", "What is 12 times 4?"]
        messages = [{"jsonrpc": "2.0", "id": 1, "method": "initialize", "params": {
            "protocolVersion": "2025-11-25", "capabilities": {},
            "clientInfo": {"name": "local-measurement", "version": "1"}}}]
        for task in tasks:
            for detail in ("full", "compact"):
                messages.append({"jsonrpc": "2.0", "id": len(messages) + 1,
                                 "method": "tools/call", "params": {
                                     "name": "route", "arguments": {"prompt": task, "detail": detail}}})
        output = subprocess.run(command + ["mcp"], input="".join(json.dumps(m) + "\n" for m in messages),
                                check=True, capture_output=True, text=True, timeout=30).stdout
        lines = output.splitlines()[1:]
        if len(lines) != len(tasks) * 2:
            raise ValueError("Unexpected number of MCP responses")
        rows = []
        for i in range(len(tasks)):
            full_line, compact_line = lines[2*i:2*i+2]
            full = json.loads(full_line)["result"]
            compact = json.loads(compact_line)["result"]
            advice = json.loads(compact["content"][0]["text"])
            expected = full["structuredContent"]
            for selected, original in zip(advice["skills"], expected["recommendations"], strict=True):
                for key in ("name", "path", "scope", "reasons"):
                    if selected[key] != original[key]:
                        raise ValueError(f"Changed recommendation field: {key}")
            if advice.get("blocked", []) != expected["exclusions"]:
                raise ValueError("Changed blocking information")
            rows.append({"case": i + 1, "skills": len(advice["skills"]),
                         "full_wire_bytes": len(full_line.encode()),
                         "compact_wire_bytes": len(compact_line.encode()),
                         "full_text_bytes": len(full["content"][0]["text"].encode()),
                         "compact_text_bytes": len(compact["content"][0]["text"].encode())})
        return {"cases": rows, "totals": {key: sum(r[key] for r in rows)
                for key in ("full_wire_bytes", "compact_wire_bytes", "full_text_bytes", "compact_text_bytes")}}


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--binary", type=Path, required=True)
    args = parser.parse_args()
    print(json.dumps(measure(args.binary.resolve(strict=True)), indent=2))


if __name__ == "__main__":
    main()
