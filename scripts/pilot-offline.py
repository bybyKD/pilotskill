#!/usr/bin/env python3
"""Exercise a disposable PilotSkill installation without starting Codex."""
import argparse
import json
import os
from pathlib import Path
import shlex
import subprocess
import tempfile
import tomllib


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--binary", type=Path, default=Path("target/release/pilotskill"))
    args = parser.parse_args()
    binary = args.binary.resolve(strict=True)

    with tempfile.TemporaryDirectory(prefix="skillpilot-pilot-") as temporary:
        base = Path(temporary).resolve()
        home = base / "home"
        project = base / "project"
        codex = base / "codex"
        for directory in (home, project / ".git", codex):
            directory.mkdir(parents=True)
        for name in ("diagnosing-bugs", "tdd", "copywriting"):
            directory = project / ".agents" / "skills" / name
            directory.mkdir(parents=True)
            (directory / "SKILL.md").write_text(
                f"---\nname: {name}\ndescription: Synthetic {name} workflow.\n---\nTest instructions.\n"
            )
        config = codex / "config.toml"
        hooks = codex / "hooks.json"
        config.write_text('[mcp_servers.existing]\ncommand = "example"\n')
        hooks.write_text(json.dumps({"hooks": {"PreToolUse": [{"hooks": [
            {"type": "command", "command": "example-hook"}
        ]}]}}))
        env = {
            "PATH": os.environ.get("PATH", ""),
            "HOME": str(home),
            "CODEX_HOME": str(codex),
            "SKILLPILOT_DB": str(base / "registry.sqlite3"),
        }
        # Restrict discovery to the synthetic root, including on machines with admin skills.
        scope = ["--no-default-roots", "--root", str(project / ".agents" / "skills")]

        def run(executable, *arguments, stdin=None):
            result = subprocess.run(
                [str(executable), *arguments], cwd=project, env=env, input=stdin,
                text=True, capture_output=True, timeout=15, check=True,
            )
            return result.stdout

        def json_run(executable, *arguments, stdin=None):
            return json.loads(run(executable, *arguments, stdin=stdin))

        checks = []
        scan = json_run(binary, *scope, "scan", "--json")
        assert scan["added"] == 3
        checks.append("synthetic scan")
        route = json_run(binary, *scope, "route", "Diagnose the bug and write regression tests", "--json")
        assert {r["name"] for r in route["recommendations"]} == {"diagnosing-bugs", "tdd"}
        checks.append("routing")

        preview = json_run(binary, "install", "--codex-home", str(codex))
        assert not (codex / "skillpilot").exists()
        run(binary, "install", "--codex-home", str(codex), "--approve", preview["approval"])
        status = json_run(binary, "status", "--codex-home", str(codex))
        assert status["health"] == "healthy"
        managed = Path(status["binary"])
        assert managed.is_relative_to(codex)
        assert tomllib.loads(config.read_text())["mcp_servers"]["skillpilot"]["command"] == str(managed)
        command = json.loads(hooks.read_text())["hooks"]["UserPromptSubmit"][0]["hooks"][0]["command"]
        assert shlex.split(command) == [str(managed), "hook", "user-prompt-submit"]
        checks.append("disposable installation")

        event = {"hook_event_name": "UserPromptSubmit", "cwd": str(project),
                 "prompt": "Diagnose the bug and write regression tests"}
        advice = json_run(managed, *scope, "hook", "user-prompt-submit", stdin=json.dumps(event))
        context = advice["hookSpecificOutput"]["additionalContext"]
        assert "diagnosing-bugs" in context and "tdd" in context
        assert json_run(managed, *scope, "hook", "user-prompt-submit", stdin="invalid") == {}
        checks.append("simulated hook and fail-open")

        messages = [
            {"jsonrpc": "2.0", "id": 1, "method": "initialize", "params": {
                "protocolVersion": "2025-11-25", "capabilities": {},
                "clientInfo": {"name": "offline-pilot", "version": "1"}}},
            {"jsonrpc": "2.0", "method": "notifications/initialized"},
            {"jsonrpc": "2.0", "id": 2, "method": "tools/call", "params": {
                "name": "route", "arguments": {"prompt": "Write marketing copy"}}},
        ]
        output = run(managed, *scope, "mcp", stdin="".join(json.dumps(m) + "\n" for m in messages))
        responses = [json.loads(line) for line in output.splitlines()]
        assert [r["id"] for r in responses] == [1, 2]
        recommendations = responses[1]["result"]["structuredContent"]["recommendations"]
        assert [r["name"] for r in recommendations] == ["copywriting"]
        checks.append("local MCP handshake and route")

        preview = json_run(binary, "uninstall", "--codex-home", str(codex))
        run(binary, "uninstall", "--codex-home", str(codex), "--approve", preview["approval"])
        assert tomllib.loads(config.read_text())["mcp_servers"]["existing"]["command"] == "example"
        assert json.loads(hooks.read_text())["hooks"]["PreToolUse"][0]["hooks"][0]["command"] == "example-hook"
        assert not json_run(binary, "status", "--codex-home", str(codex))["installed"]
        checks.append("uninstall and preservation")
        print(json.dumps({"ok": True, "checks": checks, "live_codex": False}, indent=2))


if __name__ == "__main__":
    main()
