#!/usr/bin/env python3
"""Compare offline routing on PilotSkill fixtures with a pinned Skill Router source.

Supply the reviewed upstream router.py and a locally built PilotSkill binary.
No downloads, API calls, installation or global configuration changes are made.
"""
import argparse
import hashlib
import importlib.util
import json
from pathlib import Path
import platform
import re
import subprocess
import sys
import tempfile

ROOT = Path(__file__).resolve().parents[1]
SOURCE_SHA256 = "504535acaa8b703f8300c95beaba0261793dfd920bb26c4b1bd3d391803dc45a"
STOPWORDS = set("a an and are as at be between by for from in my of on or the to with".split())


def catalog():
    source = (ROOT / "src/benchmark.rs").read_text()
    block = source.split("const CATALOG:", 1)[1].split("];", 1)[0]
    entries = re.findall(r'\(\s*"([^"]+)"\s*,\s*"([^"]+)"\s*,?\s*\)', block)
    if not entries:
        raise ValueError("Could not read the synthetic catalog")
    return entries


def triggers(name, description):
    words = re.findall(r"[a-z0-9]+", f"{name} {description}".lower())
    return tuple(sorted(set(words) - STOPWORDS))


def load_router(path):
    if hashlib.sha256(path.read_bytes()).hexdigest() != SOURCE_SHA256:
        raise ValueError("Upstream router source does not match the reviewed revision")
    spec = importlib.util.spec_from_file_location("reviewed_skill_router", path)
    if spec is None or spec.loader is None:
        raise ValueError("Cannot load upstream router")
    module = importlib.util.module_from_spec(spec)
    sys.modules[spec.name] = module
    previous = sys.dont_write_bytecode
    try:
        sys.dont_write_bytecode = True
        spec.loader.exec_module(module)
    finally:
        sys.dont_write_bytecode = previous
    return module


def run(binary, upstream):
    module = load_router(upstream)
    entries = catalog()
    router = module.SkillRouter([
        module.Skill(name=name, triggers=triggers(name, description))
        for name, description in entries
    ])
    results = []
    with tempfile.TemporaryDirectory(prefix="skillpilot-compare-") as directory:
        temp = Path(directory)
        skills = temp / "skills"
        for name, description in entries:
            folder = skills / name
            folder.mkdir(parents=True)
            (folder / "SKILL.md").write_text(
                f"---\nname: {name}\ndescription: {description}\n---\nSynthetic instructions.\n"
            )
        base = [str(binary), "--json", "--no-default-roots", "--root", str(skills),
                "--db", str(temp / "registry.db"), "--cwd", directory]

        def invoke(args):
            return json.loads(subprocess.run(base + args, check=True, capture_output=True,
                                             text=True, timeout=15).stdout)

        invoke(["scan"])
        for suite in ("core", "stress", "holdout"):
            cases = json.loads((ROOT / f"fixtures/benchmark/{suite}-v1.json").read_text())
            rows = []
            for i, case in enumerate(cases, 1):
                groups = case["groups"]
                # Compare one decision per router. Multi-workflow cases are excluded.
                if len(groups) > 1:
                    continue
                task = case["prompt"]
                pilot = invoke(["route", "--max-skills", "1", "--", task])
                pilot_pick = next((r["name"] for r in pilot["recommendations"]), None)
                plan = router.route(task)
                upstream_pick = (max(plan.routed_skills, key=lambda r: r.confidence).name
                                 if plan.routed_skills else None)
                expected = groups[0] if groups else []
                def correct(pick):
                    return pick in expected if expected else pick is None
                rows.append({"case": i, "pilot": pilot_pick, "router": upstream_pick,
                             "pilot_correct": correct(pilot_pick),
                             "router_correct": correct(upstream_pick)})
            results.append({"suite": suite, "eligible": len(rows),
                            "excluded_multi_group": len(cases) - len(rows),
                            "pilot_correct": sum(r["pilot_correct"] for r in rows),
                            "router_correct": sum(r["router_correct"] for r in rows),
                            "differences": [r for r in rows if r["pilot_correct"] != r["router_correct"]]})
    return {"platform": f"{platform.system()} {platform.machine()}",
            "upstream_source_sha256": SOURCE_SHA256, "suites": results}


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--binary", type=Path, required=True)
    parser.add_argument("--router-source", type=Path, required=True,
                        help="Reviewed src/skill_router/router.py from the pinned upstream revision")
    args = parser.parse_args()
    print(json.dumps(run(args.binary.resolve(), args.router_source.resolve()), indent=2))


if __name__ == "__main__":
    main()
