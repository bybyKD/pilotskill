#!/usr/bin/env python3
"""Record isolated synthetic previews for the website's routing lab."""
import argparse
import json
from pathlib import Path
import subprocess
import tempfile

ROOT = Path(__file__).resolve().parents[1]
SKILLS = [
    ("diagnosing-bugs", "Diagnose bugs and investigate failures"),
    ("tdd", "Write regression tests using test driven development"),
    ("code-review", "Review code changes for correctness"),
    ("prototype", "Prototype uncertain interactions and state models"),
]
PROMPTS = [
    "Diagnose the bug and write regression tests",
    "Review this code",
    "Prototype the interaction",
    "What does this function return?",
]


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--binary", required=True, type=Path)
    args = parser.parse_args()
    examples = []
    with tempfile.TemporaryDirectory() as tmp:
        root = Path(tmp) / "skills"
        for name, description in SKILLS:
            folder = root / name
            folder.mkdir(parents=True)
            (folder / "SKILL.md").write_text(
                f"---\nname: {name}\ndescription: {description}\n---\nSynthetic example.\n")
        for prompt in PROMPTS:
            result = subprocess.run(
                [str(args.binary.resolve(strict=True)), "--cwd", tmp, "--no-default-roots",
                 "--root", str(root), "--json", "preview", prompt],
                check=True, capture_output=True, text=True)
            report = json.loads(result.stdout)
            examples.append({
                "prompt": prompt,
                "recommendations": [
                    {"name": item["name"], "reasons": item["reasons"]}
                    for item in report["recommendations"]
                ],
                "estimated_tokens": report["estimated_tokens"],
                "token_budget": report["token_budget"],
            })
    (ROOT / "site-docs/examples.json").write_text(json.dumps(examples, indent=2) + "\n")


if __name__ == "__main__":
    main()
