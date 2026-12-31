#!/usr/bin/env python3
"""Render the synthetic CLI demo as an SVG for the README."""
import argparse
from html import escape
from pathlib import Path
import subprocess

ROOT = Path(__file__).resolve().parents[1]


def render(binary):
    result = subprocess.run([str(binary), "demo"], check=True, capture_output=True,
                            text=True, timeout=20)
    lines = ["$ pilotskill demo", "", *result.stdout.rstrip().splitlines()]
    height = 72 + len(lines) * 25
    text = "\n".join(
        f'<text x="26" y="{60 + i * 25}" fill="{("#9ee6b8" if i == 0 else "#e4e8ef")}">{escape(line)}</text>'
        for i, line in enumerate(lines)
    )
    return f'''<svg xmlns="http://www.w3.org/2000/svg" width="760" height="{height}" viewBox="0 0 760 {height}" role="img" aria-labelledby="title desc">
<title id="title">PilotSkill sample routing demo</title>
<desc id="desc">Output of pilotskill demo using a temporary sample catalog.</desc>
<rect width="760" height="{height}" rx="12" fill="#171b23"/>
<circle cx="26" cy="22" r="5" fill="#ff6b68"/><circle cx="43" cy="22" r="5" fill="#f6c358"/><circle cx="60" cy="22" r="5" fill="#63c982"/>
<g font-family="ui-monospace, SFMono-Regular, Consolas, monospace" font-size="15" xml:space="preserve">
{text}
</g>
</svg>
'''


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--binary", required=True, type=Path)
    parser.add_argument("--output", type=Path, default=ROOT / "assets/demo.svg")
    args = parser.parse_args()
    args.output.write_text(render(args.binary.resolve(strict=True)))


if __name__ == "__main__":
    main()
