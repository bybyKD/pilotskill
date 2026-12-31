"""Validate sample hook inputs and real adapter outputs against pinned Codex schemas.

Requires jsonschema and a built target/debug/pilotskill. Fetches public schemas
from the Codex release tag unless CODEX_SCHEMA_DIR points to a local copy.
"""
import json
import os
from pathlib import Path
import subprocess
import tempfile
import urllib.request

from jsonschema import validate

ROOT = Path(__file__).resolve().parents[1]
BASE = "https://raw.githubusercontent.com/openai/codex/rust-v0.164.0/codex-rs/hooks/schema/generated/"
LOCAL = os.environ.get("CODEX_SCHEMA_DIR")


def schema(name):
    if LOCAL:
        return json.loads((Path(LOCAL) / name).read_text())
    with urllib.request.urlopen(BASE + name, timeout=15) as response:
        return json.load(response)


def main():
    with tempfile.TemporaryDirectory() as directory:
        work = Path(directory).resolve()
        skill = work / "skills" / "tdd"
        skill.mkdir(parents=True)
        (skill / "SKILL.md").write_text("---\nname: tdd\ndescription: Test driven development\n---\nInstructions\n")
        base = [str(ROOT / "target/debug/pilotskill"), "--db", str(work / "db"),
                "--cwd", str(work), "--no-default-roots", "--root", str(work / "skills")]
        subprocess.run(base + ["scan"], check=True, stdout=subprocess.DEVNULL)
        common = {"cwd": str(work), "session_id": "session", "turn_id": "turn",
                  "model": "test", "permission_mode": "default", "transcript_path": None}
        cases = [
            ("user-prompt-submit", "UserPromptSubmit", {"prompt": "Use tdd"}),
            ("post-tool-use", "PostToolUse", {"tool_name": "Bash", "tool_input": {"command": "true"},
                                               "tool_response": {}, "tool_use_id": "tool"}),
        ]
        for command, event, fields in cases:
            payload = dict(common, hook_event_name=event, **fields)
            validate(payload, schema(command + ".command.input.schema.json"))
            output = subprocess.check_output(base + ["hook", command], input=json.dumps(payload).encode())
            result = json.loads(output)
            validate(result, schema(command + ".command.output.schema.json"))
            if event == "UserPromptSubmit":
                assert result["hookSpecificOutput"]["hookEventName"] == event
            print(event, "input and output validated")


if __name__ == "__main__":
    main()
