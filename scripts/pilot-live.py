#!/usr/bin/env python3
"""Run four read-only Codex pilot sessions on synthetic tasks with explicit consent."""
import argparse
import json
import os
from pathlib import Path
import shutil
import subprocess
import tempfile

MODEL = "gpt-6-luna"
EFFORT = "medium"
TASKS = {
    "debug": (
        "average.py",
        "def average(values):\n    \"\"\"Return 0 for an empty list, otherwise the arithmetic mean.\"\"\"\n    return sum(values) / len(values)\n",
        "Diagnose the bug in average.py. Explain the cause, propose a fix and suggest regression tests.",
        ("empty", "zero"),
    ),
    "review": (
        "access.py",
        "def can_enter(age):\n    \"\"\"Allow users aged 18 or older.\"\"\"\n    return age > 18\n",
        "Review this code in access.py for correctness. Identify any issue and propose a fix.",
        ("18", "boundary"),
    ),
}


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--execute", action="store_true", help="authorize up to four live model runs")
    parser.add_argument("--binary", type=Path, default=Path("target/release/pilotskill"))
    parser.add_argument("--output", type=Path, default=Path("docs/reports/PILOT_LIVE.json"))
    args = parser.parse_args()
    binary = args.binary.resolve(strict=True)
    codex = shutil.which("codex")
    if not codex:
        raise SystemExit("Codex CLI not found")
    if not args.execute:
        print("Plan: four read-only runs, GPT-6 Luna, medium effort, two tasks with and without MCP advice.")
        print("Pass --execute to start. Live runs consume Codex usage.")
        return
    if args.output.exists():
        raise SystemExit("Report already exists. Choose a new path with --output before starting.")

    # Keep authentication in its existing location. Never copy credentials.
    codex_home = Path(os.environ.get("CODEX_HOME", Path.home() / ".codex")).resolve()
    with tempfile.TemporaryDirectory(prefix="skillpilot-live-pilot-") as temporary:
        base = Path(temporary).resolve()
        project, home, skills = base / "project", base / "home", base / "skills"
        for directory in (project, home, skills):
            directory.mkdir()
        env = os.environ.copy()
        for key in ("OPENAI_API_KEY", "CODEX_API_KEY", "OPENAI_BASE_URL"):
            env.pop(key, None)
        env.update(HOME=str(home), CODEX_HOME=str(codex_home))
        db = base / "registry.sqlite3"
        for name in ("diagnosing-bugs", "code-review", "tdd"):
            directory = skills / name
            directory.mkdir()
            (directory / "SKILL.md").write_text(
                f"---\nname: {name}\ndescription: Synthetic {name} workflow.\n---\n"
                "Inspect the requested code, explain evidence and propose focused checks. Do not edit files.\n"
            )
        for filename, content, _, _ in TASKS.values():
            (project / filename).write_text(content)
        scope = ["--db", str(db), "--cwd", str(project), "--no-default-roots", "--root", str(skills)]
        subprocess.run([str(binary), *scope, "scan", "--json"], env=env, cwd=project,
                       capture_output=True, check=True, timeout=20)
        login = subprocess.run([codex, "login", "status"], env=env, cwd=project,
                               capture_output=True, timeout=20)
        if login.returncode:
            raise SystemExit("Existing Codex authentication is unavailable; no model runs started.")
        schema = base / "answer-schema.json"
        schema.write_text(json.dumps({
            "type": "object", "properties": {
                key: {"type": "string"} for key in ("finding", "fix", "tests")
            }, "required": ["finding", "fix", "tests"], "additionalProperties": False,
        }))
        report = {"model": MODEL, "effort": EFFORT, "integration": "MCP only; hooks disabled",
                  "max_runs": 4, "runs": []}

        def save():
            args.output.parent.mkdir(parents=True, exist_ok=True)
            args.output.write_text(json.dumps(report, indent=2) + "\n")

        # Alternate conditions to reduce order effects. No retries after a live failure.
        for task, assisted in (("debug", False), ("debug", True), ("review", True), ("review", False)):
            filename, _, task_prompt, markers = TASKS[task]
            prompt = (
                "Work only with the provided synthetic files. Do not edit files or access the web. "
                "If the PilotSkill route tool is available, call it once for this task and read "
                "any relevant recommended skill instructions. "
                f"Task file: {filename}. {task_prompt}"
            )
            command = [
                codex, "exec", "--ignore-user-config", "--ephemeral", "--skip-git-repo-check",
                "--sandbox", "read-only", "--disable", "hooks", "--disable", "plugins",
                "--disable", "apps", "--disable", "skill_search",
                "--enable", "skip_host_skill_discovery", "--model", MODEL,
                "-c", f'model_reasoning_effort="{EFFORT}"', "-c", "project_doc_max_bytes=0",
                "--output-schema", str(schema), "--json",
            ]
            if assisted:
                command += [
                    "-c", "mcp_servers.skillpilot.command=" + json.dumps(str(binary)),
                    "-c", "mcp_servers.skillpilot.args=" + json.dumps([*scope, "mcp"]),
                ]
            command.append(prompt)
            record = {"task": task, "assisted": assisted}
            try:
                result = subprocess.run(command, env=env, cwd=project, capture_output=True,
                                        text=True, timeout=240)
            except subprocess.TimeoutExpired:
                record["status"] = "timeout"
                report["runs"].append(record)
                save()
                raise SystemExit("A run timed out. Stopped without retrying.")
            events = []
            for line in result.stdout.splitlines():
                try:
                    events.append(json.loads(line))
                except json.JSONDecodeError:
                    pass
            calls = [e.get("item", {}) for e in events
                     if e.get("type") == "item.completed"
                     and e.get("item", {}).get("type") == "mcp_tool_call"
                     and e.get("item", {}).get("server") == "skillpilot"
                     and e.get("item", {}).get("tool") == "route"]
            answers = [e.get("item", {}).get("text", "") for e in events
                       if e.get("type") == "item.completed"
                       and e.get("item", {}).get("type") == "agent_message"]
            usage = next((e.get("usage", {}) for e in reversed(events)
                          if e.get("type") == "turn.completed"), {})
            answer = answers[-1].lower() if answers else ""
            record.update({
                "status": "completed" if result.returncode == 0 and usage else "failed",
                "route_calls": len(calls),
                "route_success": any(c.get("status") == "completed" for c in calls),
                "quality_markers": {m: m in answer for m in markers},
                "usage": {k: usage[k] for k in ("input_tokens", "cached_input_tokens",
                          "output_tokens", "reasoning_output_tokens") if k in usage},
            })
            report["runs"].append(record)
            save()
            print(task, "assisted" if assisted else "baseline", record["status"], flush=True)
            if record["status"] != "completed":
                raise SystemExit("A Codex run failed. Stopped without retrying.")
        print("Saved redacted pilot report.")


if __name__ == "__main__":
    main()
