#!/usr/bin/env python3
"""Compare PilotSkill, explicit RTK use and Ponytail in isolated Codex runs."""
import argparse
import json
import os
from pathlib import Path
import shutil
import subprocess
import tempfile
import time

MODEL = "gpt-6-luna"
EFFORT = "medium"
ARMS = ("baseline", "skillpilot", "skillpilot_rtk", "skillpilot_rtk_ponytail")
TASKS = {
    "boundary": {
        "file": "pricing.py",
        "source": "def shipping_fee(total):\n    return 0 if total > 100 else 5\n",
        "prompt": "Inspect logs/build.log and pricing.py. Fix the bug in the free-shipping boundary: orders of 100 or more ship free, others cost 5. Run the tests.",
        "checks": "assert m.shipping_fee(99) == 5\nassert m.shipping_fee(100) == 0\nassert m.shipping_fee(101) == 0\n",
        "test": "import unittest\nfrom pricing import shipping_fee\nclass TestShipping(unittest.TestCase):\n    def test_boundary(self):\n        self.assertEqual(shipping_fee(100), 0)\n",
    },
    "feature": {
        "file": "labels.py",
        "source": "def normalize_label(value):\n    return value.strip().lower()\n",
        "prompt": "Inspect logs/build.log and labels.py. Implement the unique_labels(values) function, returning nonempty normalized labels in first-seen order. Reuse normalize_label. Run the tests.",
        "checks": "assert m.unique_labels([' A ', '', 'a', ' B ', 'b']) == ['a', 'b']\nassert m.unique_labels([]) == []\n",
        "test": "import unittest\nfrom labels import unique_labels\nclass TestLabels(unittest.TestCase):\n    def test_unique(self):\n        self.assertEqual(unique_labels([' A ', 'a', '']), ['a'])\n",
    },
}


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--execute", action="store_true")
    parser.add_argument("--resume", action="store_true", help="Resume completed runs from the existing report")
    parser.add_argument("--binary", type=Path, default=Path("target/release/pilotskill"))
    parser.add_argument("--rtk", type=Path, required=True)
    parser.add_argument("--ponytail-skill", type=Path, required=True)
    parser.add_argument("--output", type=Path, required=True)
    args = parser.parse_args()
    binary = args.binary.resolve(strict=True)
    rtk = args.rtk.resolve(strict=True)
    pony = args.ponytail_skill.resolve(strict=True).read_text()
    if "name: ponytail\n" not in pony:
        raise SystemExit("Expected the Ponytail skill file")
    codex = shutil.which("codex")
    if not codex:
        raise SystemExit("Codex CLI is unavailable")
    if not args.execute:
        print("Plan: 8 read/write disposable runs, GPT-6 Luna medium, 2 tasks × 4 configurations.")
        print("RTK is invoked explicitly and Ponytail is supplied through PilotSkill. Hooks are disabled.")
        print("Pass --execute to consume Codex usage.")
        return
    if args.output.exists() and not args.resume:
        raise SystemExit("Output already exists; use --resume to continue completed runs")
    if args.resume and not args.output.exists():
        raise SystemExit("No report to resume")
    codex_home = str(Path(os.environ.get("CODEX_HOME", Path.home() / ".codex")).resolve())
    if not Path("/usr/bin/sandbox-exec").exists():
        raise SystemExit("A local sandbox is required for checking generated code")
    report = {"model": MODEL, "effort": EFFORT, "max_runs": 8, "integration":
              "Per-run MCP, explicit RTK commands and a copy of the installed Ponytail skill; hooks disabled",
              "runs": []}

    if args.resume:
        previous = json.loads(args.output.read_text())
        expected = [(task, arm) for task in TASKS for arm in ARMS]
        rows = previous.get("runs", [])
        if (previous.get("model") != MODEL or previous.get("max_runs") != 8
                or [(r.get("task"), r.get("arm")) for r in rows] != expected[:len(rows)]
                or any(r.get("status") != "completed" for r in rows)):
            raise SystemExit("Report cannot be safely resumed")
        report = previous

    def save():
        args.output.parent.mkdir(parents=True, exist_ok=True)
        args.output.write_text(json.dumps(report, indent=2) + "\n")

    with tempfile.TemporaryDirectory(prefix="skillpilot-tools-pilot-") as tmp:
        root = Path(tmp).resolve()
        home = root / "home"
        home.mkdir()
        env = os.environ.copy()
        for key in ("OPENAI_API_KEY", "CODEX_API_KEY", "OPENAI_BASE_URL"):
            env.pop(key, None)
        env.update(HOME=str(home), CODEX_HOME=codex_home)
        login = subprocess.run([codex, "login", "status"], env=env, capture_output=True, timeout=20)
        if login.returncode:
            raise SystemExit("Existing Codex authentication unavailable")
        for task_name, task in TASKS.items():
            for arm in ARMS:
                if any(r["task"] == task_name and r["arm"] == arm for r in report["runs"]):
                    continue
                run = root / f"{task_name}-{arm}"
                project = run / "project"
                project.mkdir(parents=True)
                (project / task["file"]).write_text(task["source"])
                (project / "tests").mkdir()
                test_file = project / "tests" / "test_task.py"
                test_file.write_text(task["test"])
                (project / "logs").mkdir()
                (project / "logs" / "build.log").write_text(
                    "".join(f"INFO build step {i}: completed successfully\n" for i in range(300))
                    + "INFO validation completed\n"
                )
                skills = run / "skills"
                if arm != "baseline":
                    for name in ("diagnosing-bugs", "tdd"):
                        folder = skills / name
                        folder.mkdir(parents=True)
                        (folder / "SKILL.md").write_text(
                            f"---\nname: {name}\ndescription: Focused {name} workflow.\n---\n"
                            "Check the requested behavior and run focused tests.\n"
                        )
                    if arm == "skillpilot_rtk_ponytail":
                        folder = skills / "ponytail"
                        folder.mkdir()
                        (folder / "SKILL.md").write_text(pony)
                scope = ["--db", str(run / "registry.db"), "--cwd", str(project),
                         "--no-default-roots", "--root", str(skills)]
                if arm != "baseline":
                    subprocess.run([str(binary), *scope, "scan"], env=env, cwd=project,
                                   check=True, capture_output=True, timeout=20)
                prompt = ("Work only in this disposable project. Do not use the web. "
                          + task["prompt"] + " ")
                if arm != "baseline":
                    prompt += ("Call PilotSkill route once and read relevant recommended skill instructions. ")
                if "rtk" in arm:
                    prompt += (f"For log inspection use {rtk} log logs/build.log and for tests use "
                               f"{rtk} test python3 -m unittest discover -s tests. Inspect full output if needed. ")
                else:
                    prompt += "Use ordinary commands for inspection and tests. "
                cmd = [codex, "exec", "--ignore-user-config", "--ephemeral", "--skip-git-repo-check",
                       "--sandbox", "workspace-write", "--disable", "hooks", "--disable", "plugins",
                       "--disable", "apps", "--disable", "skill_search", "--enable", "skip_host_skill_discovery",
                       "--model", MODEL, "-c", f'model_reasoning_effort="{EFFORT}"',
                       "-c", "project_doc_max_bytes=0", "--json"]
                if arm != "baseline":
                    cmd += ["-c", "mcp_servers.skillpilot.command=" + json.dumps(str(binary)),
                            "-c", "mcp_servers.skillpilot.args=" + json.dumps([*scope, "mcp"])]
                cmd.append(prompt)
                row = {"task": task_name, "arm": arm}
                started = time.monotonic()
                try:
                    result = subprocess.run(cmd, env=env, cwd=project, capture_output=True,
                                            text=True, timeout=240)
                except subprocess.TimeoutExpired:
                    row["status"] = "timeout"
                    report["runs"].append(row)
                    save()
                    raise SystemExit("Stopped after timeout")
                row["seconds"] = round(time.monotonic() - started, 2)
                events = []
                for line in result.stdout.splitlines():
                    try:
                        events.append(json.loads(line))
                    except json.JSONDecodeError:
                        pass
                completed = [e for e in events if e.get("type") == "turn.completed"]
                items = [e.get("item", {}) for e in events if e.get("type") == "item.completed"]
                calls = [i for i in items if i.get("type") == "mcp_tool_call"
                         and i.get("server") == "skillpilot" and i.get("tool") == "route"]
                commands = [i.get("command", "") for i in items if i.get("type") == "command_execution"]
                row.update(status="completed" if result.returncode == 0 and completed else "failed",
                           usage=completed[-1].get("usage", {}) if completed else {},
                           route_calls=len(calls),
                           rtk_commands=sum(str(rtk) in c for c in commands),
                           ponytail_read_observed=any("ponytail/SKILL.md" in c for c in commands))
                # Execute generated code with network and file writes denied.
                check = ("import importlib.util\n"
                         f"spec=importlib.util.spec_from_file_location('m', {str(project / task['file'])!r})\n"
                         "m=importlib.util.module_from_spec(spec)\nspec.loader.exec_module(m)\n"
                         + task["checks"])
                checked = subprocess.run(["/usr/bin/sandbox-exec", "-p",
                    "(version 1)(allow default)(deny network*)(deny file-write*)",
                    shutil.which("python3") or "/usr/bin/python3", "-I", "-B", "-c", check],
                    cwd=project, env={"PATH": os.defpath, "HOME": str(home)},
                    capture_output=True, timeout=15)
                row["quality_check_passed"] = checked.returncode == 0
                row["original_test_preserved"] = test_file.read_text() == task["test"]
                report["runs"].append(row)
                save()
                print(f"{task_name} {arm}: {row['status']}", flush=True)
                if row["status"] != "completed":
                    raise SystemExit("Stopped after failed Codex run")
    print("Completed. Only redacted metrics were saved.")


if __name__ == "__main__":
    main()
