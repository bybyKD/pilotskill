#!/usr/bin/env python3
"""Validate two read-only Codex MCP sessions in a disposable project."""
import argparse
import json
import os
from pathlib import Path
import shutil
import subprocess
import tempfile

MODEL = "gpt-6-luna"
EFFORT = "medium"
CASES = (
    ("debug", "diagnosing-bugs", "average.py",
     'def average(values):\n    """Return 0 for an empty list."""\n    return sum(values) / len(values)\n',
     "Diagnose the bug in average.py and explain the fix.", ("empty", "zero")),
    ("review", "code-review", "access.py",
     'def can_enter(age):\n    """Allow ages 18 and older."""\n    return age > 18\n',
     "Review access.py for correctness and explain the boundary issue.", ("18",)),
)


def returned_skill_names(calls):
    """Extract names from tool results without retaining their raw contents."""
    names = set()

    def visit(value, depth=0):
        if depth > 12:
            return
        if isinstance(value, dict):
            for key, child in value.items():
                if key in ("skills", "recommendations") and isinstance(child, list):
                    for item in child:
                        if isinstance(item, dict) and isinstance(item.get("name"), str):
                            name = item["name"]
                            if len(name) <= 64 and all(c.isalnum() or c in "-_" for c in name):
                                names.add(name)
                elif key in ("result", "content", "text", "structuredContent", "structured_content"):
                    visit(child, depth + 1)
        elif isinstance(value, list):
            for child in value:
                visit(child, depth + 1)
        elif isinstance(value, str) and len(value) <= 262144:
            try:
                visit(json.loads(value), depth + 1)
            except json.JSONDecodeError:
                pass

    for call in calls:
        visit(call)
    return sorted(names)


def check_hooks(binary):
    """Exercise the hook locally with synthetic events. No Codex session starts."""
    results = []
    with tempfile.TemporaryDirectory(prefix="pilotskill-hook-check-") as temporary:
        base = Path(temporary)
        project, skills = base / "project", base / "skills"
        project.mkdir()
        skills.mkdir()
        folder = skills / "diagnosing-bugs"
        folder.mkdir()
        (folder / "SKILL.md").write_text(
            "---\nname: diagnosing-bugs\ndescription: Diagnose bugs.\n---\nInspect the bug.\n")
        scope = ["--db", str(base / "registry.db"), "--cwd", str(project),
                 "--no-default-roots", "--root", str(skills)]
        subprocess.run([str(binary), *scope, "scan"], check=True, capture_output=True, timeout=20)
        for name, prompt, expected in (("positive", "Diagnose the bug", True),
                                       ("negative", "What is 2 + 2?", False)):
            event = {"hook_event_name": "UserPromptSubmit", "cwd": str(project), "prompt": prompt}
            result = subprocess.run([str(binary), *scope, "hook", "user-prompt-submit"],
                                    input=json.dumps(event), text=True, capture_output=True,
                                    check=True, timeout=10)
            output = json.loads(result.stdout)
            context = output.get("hookSpecificOutput", {}).get("additionalContext", "")
            matched = ("diagnosing-bugs" in context) == expected
            results.append({"case": name, "passed": matched})
    return {"integration": "local synthetic hook events; no live Codex hook trust tested",
            "cases": results}


def check_mcp(binary):
    """Verify actual MCP response names locally using the same synthetic tasks."""
    results = []
    with tempfile.TemporaryDirectory(prefix="pilotskill-mcp-check-") as temporary:
        base = Path(temporary)
        project, skills = base / "project", base / "skills"
        project.mkdir()
        skills.mkdir()
        for _, name, filename, content, _, _ in CASES:
            folder = skills / name
            folder.mkdir()
            (folder / "SKILL.md").write_text(
                f"---\nname: {name}\ndescription: {name} workflow for code correctness.\n---\n"
                "Inspect the requested code, explain the cause and suggest a focused test. Do not edit.\n")
            (project / filename).write_text(content)
        scope = ["--db", str(base / "registry.db"), "--cwd", str(project),
                 "--no-default-roots", "--root", str(skills)]
        subprocess.run([str(binary), *scope, "scan"], check=True, capture_output=True, timeout=20)
        for name, expected, _, _, task, _ in CASES:
            messages = [
                {"jsonrpc": "2.0", "id": 1, "method": "initialize", "params": {
                    "protocolVersion": "2025-11-25", "capabilities": {},
                    "clientInfo": {"name": "validation", "version": "1"}}},
                {"jsonrpc": "2.0", "method": "notifications/initialized"},
                {"jsonrpc": "2.0", "id": 2, "method": "tools/call", "params": {
                    "name": "route", "arguments": {"prompt": task}}},
            ]
            response = subprocess.run([str(binary), *scope, "mcp"],
                                      input="".join(json.dumps(m) + "\n" for m in messages),
                                      capture_output=True, text=True, check=True, timeout=20)
            events = [json.loads(line) for line in response.stdout.splitlines()]
            reply = next(e for e in events if e.get("id") == 2)
            names = returned_skill_names([reply])
            results.append({"case": name, "returned_skills": names,
                            "expected_skill_observed": expected in names})
    return {"integration": "local MCP protocol checks; no Codex session", "cases": results}


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--binary", type=Path, default=Path("target/release/pilotskill"))
    parser.add_argument("--output", type=Path, default=Path("docs/reports/CODEX_INTEGRATION_LIVE.json"))
    parser.add_argument("--execute", action="store_true")
    parser.add_argument("--check-hooks", action="store_true", help="Run offline synthetic hook checks only")
    parser.add_argument("--check-mcp", action="store_true", help="Check local MCP responses without a model")
    parser.add_argument("--approve-runs", type=int, choices=[2])
    args = parser.parse_args()
    if args.check_mcp:
        if args.check_hooks or args.execute or args.approve_runs:
            parser.error("--check-mcp cannot be combined with other checks or live execution")
        report = check_mcp(args.binary.resolve(strict=True))
        print(json.dumps(report, indent=2))
        if not all(case["expected_skill_observed"] for case in report["cases"]):
            raise SystemExit(1)
        return
    if args.check_hooks:
        if args.execute or args.approve_runs:
            parser.error("--check-hooks cannot be combined with live execution")
        report = check_hooks(args.binary.resolve(strict=True))
        print(json.dumps(report, indent=2))
        if not all(case["passed"] for case in report["cases"]):
            raise SystemExit(1)
        return
    if not args.execute:
        print("Plan: 2 read-only GPT-6 Luna medium sessions using PilotSkill MCP.")
        print("Hooks remain disabled. Pass --execute --approve-runs 2 to consume Codex usage.")
        return
    if args.approve_runs != 2:
        parser.error("--execute requires --approve-runs 2")
    binary = args.binary.resolve(strict=True)
    codex = shutil.which("codex")
    if not codex:
        raise SystemExit("Codex CLI unavailable")
    if args.output.exists():
        raise SystemExit("Report already exists; choose a new output path")
    codex_home = Path(os.environ.get("CODEX_HOME", Path.home() / ".codex")).resolve()
    report = {"model_requested": MODEL, "effort": EFFORT, "max_runs": 2,
              "integration": "MCP only; hooks and host skill discovery disabled",
              "runs": []}

    def save():
        args.output.parent.mkdir(parents=True, exist_ok=True)
        args.output.write_text(json.dumps(report, indent=2) + "\n")

    with tempfile.TemporaryDirectory(prefix="pilotskill-codex-validation-") as temporary:
        base = Path(temporary)
        project, home, skills = base / "project", base / "home", base / "skills"
        for path in (project, home, skills):
            path.mkdir()
        env = os.environ.copy()
        for key in ("OPENAI_API_KEY", "CODEX_API_KEY", "OPENAI_BASE_URL"):
            env.pop(key, None)
        env.update(HOME=str(home), CODEX_HOME=str(codex_home))
        login = subprocess.run([codex, "login", "status"], cwd=project, env=env,
                               capture_output=True, timeout=20)
        if login.returncode:
            raise SystemExit("Existing Codex authentication unavailable; no runs started")
        for _, name, filename, content, _, _ in CASES:
            folder = skills / name
            folder.mkdir()
            (folder / "SKILL.md").write_text(
                f"---\nname: {name}\ndescription: {name} workflow for code correctness.\n---\n"
                "Inspect the requested code, explain the cause and suggest a focused test. Do not edit.\n")
            (project / filename).write_text(content)
        scope = ["--db", str(base / "registry.db"), "--cwd", str(project),
                 "--no-default-roots", "--root", str(skills)]
        subprocess.run([str(binary), *scope, "scan"], cwd=project, env=env,
                       check=True, capture_output=True, timeout=20)
        for name, expected, filename, _, task, markers in CASES:
            prompt = (f"Work only with {filename} in this disposable project. Do not edit or use the web. "
                      f"Call the PilotSkill route MCP tool once for this task, then read any relevant "
                      f"recommended skill instructions. {task}")
            command = [codex, "exec", "--ignore-user-config", "--ignore-rules", "--ephemeral",
                       "--skip-git-repo-check", "--sandbox", "read-only",
                       "--disable", "hooks", "--disable", "plugins", "--disable", "apps",
                       "--disable", "skill_search", "--enable", "skip_host_skill_discovery",
                       "--model", MODEL, "-c", f'model_reasoning_effort="{EFFORT}"',
                       "-c", "project_doc_max_bytes=0",
                       "-c", "mcp_servers.skillpilot.command=" + json.dumps(str(binary)),
                       "-c", "mcp_servers.skillpilot.args=" + json.dumps([*scope, "mcp"]),
                       "--json", prompt]
            record = {"case": name, "expected_skill": expected}
            try:
                result = subprocess.run(command, cwd=project, env=env, capture_output=True,
                                        text=True, timeout=240)
            except subprocess.TimeoutExpired:
                record["status"] = "timeout"
                report["runs"].append(record)
                save()
                raise SystemExit("Timed out. No retries or further runs.")
            events = []
            for line in result.stdout.splitlines():
                try:
                    events.append(json.loads(line))
                except json.JSONDecodeError:
                    pass
            calls = [e.get("item", {}) for e in events if e.get("type") == "item.completed"
                     and e.get("item", {}).get("type") == "mcp_tool_call"
                     and e["item"].get("server") == "skillpilot"
                     and e["item"].get("tool") == "route"]
            answers = [e.get("item", {}).get("text", "") for e in events
                       if e.get("type") == "item.completed"
                       and e.get("item", {}).get("type") == "agent_message"]
            usage = next((e.get("usage", {}) for e in reversed(events)
                          if e.get("type") == "turn.completed"), {})
            answer = answers[-1].lower() if answers else ""
            names = returned_skill_names(calls)
            record.update({
                "returned_skills": names,
                "expected_skill_observed": expected in names if names else None,
                "status": "completed" if result.returncode == 0 and usage else "failed",
                "route_calls": len(calls),
                "route_success": any(c.get("status") == "completed" for c in calls),
                "answer_markers": {m: m in answer for m in markers},
                "usage": {k: usage[k] for k in ("input_tokens", "cached_input_tokens",
                          "output_tokens", "reasoning_output_tokens") if k in usage},
            })
            report["runs"].append(record)
            save()
            print(name, record["status"], "route_success:", record["route_success"], flush=True)
            if record["status"] != "completed" or not record["route_success"]:
                raise SystemExit("Integration failed. Stopped without retrying.")


if __name__ == "__main__":
    main()
