#!/usr/bin/env python3
"""Render a README tour from real CLI results in an isolated synthetic catalog.

Requires Pillow and a built pilotskill binary. No user skill files are read.
"""
import argparse
import json
from pathlib import Path
import runpy
import subprocess
import tempfile

from PIL import Image, ImageDraw

ROOT = Path(__file__).resolve().parents[1]
art = runpy.run_path(str(ROOT / "scripts/render-launch.py"))
font, mark = art["font"], art["mark"]
INK, PANEL, LINE = art["INK"], art["PANEL"], art["LINE"]
TEXT, MUTED, LIME, ORANGE = (art[k] for k in ("TEXT", "MUTED", "LIME", "ORANGE"))


def results(binary):
    with tempfile.TemporaryDirectory(prefix="pilotskill-demo-") as tmp:
        root = Path(tmp) / "skills"
        for name, description in [
            ("diagnosing-bugs", "Diagnose bugs and investigate failing behavior"),
            ("tdd", "Write tests and regression tests using test driven development"),
            ("code-review", "Review code changes for bugs"),
        ]:
            folder = root / name
            folder.mkdir(parents=True)
            (folder / "SKILL.md").write_text(
                f"---\nname: {name}\ndescription: {description}\n---\nSynthetic example.\n"
            )
        prompts = ["Diagnose the bug and write regression tests", "What is 2 + 2?"]
        output = []
        for prompt in prompts:
            run = subprocess.run(
                [str(binary), "--cwd", tmp, "--no-default-roots", "--root", str(root),
                 "--json", "preview", prompt],
                check=True, capture_output=True, text=True, timeout=20,
            )
            output.append((prompt, json.loads(run.stdout)))
        return output


def render(binary, output):
    examples = results(binary)
    frames, durations = [], []

    def frame(step, prompt="", recommendations=None, final=False):
        im = Image.new("RGB", (1000, 560), INK)
        d = ImageDraw.Draw(im)
        mark(d, 42, 29, .85)
        d.text((88, 26), "PilotSkill", font=font(29, bold=True), fill=TEXT)
        d.text((737, 35), "CODEX / LOCAL", font=font(15, mono=True), fill=LIME)
        d.line((40, 88, 960, 88), fill=LINE, width=2)
        d.text((42, 104), step, font=font(18, mono=True), fill=MUTED)
        d.rounded_rectangle((40, 150, 960, 510), 18, fill=PANEL, outline=LINE, width=2)
        for i, color in enumerate((ORANGE, "#e9c46a", LIME)):
            d.ellipse((61 + i*20, 169, 72 + i*20, 180), fill=color)
        d.text((136, 164), "Local preview", font=font(17, mono=True), fill=MUTED)
        d.line((41, 198, 959, 198), fill=LINE, width=2)
        if final:
            d.text((65, 231), "Try it locally.", font=font(44, bold=True), fill=TEXT)
            d.text((67, 310), "$ pilotskill demo", font=font(26, mono=True), fill=LIME)
            d.text((67, 376), "Install a skill pack when you are ready.", font=font(22), fill=MUTED)
        else:
            d.text((65, 221), "$ pilotskill preview", font=font(21, mono=True), fill=LIME)
            d.text((65, 254), '"' + prompt + '"', font=font(20, mono=True), fill=TEXT)
            if recommendations is not None:
                d.line((65, 302, 935, 302), fill=LINE, width=2)
                if recommendations:
                    for i, item in enumerate(recommendations[:3]):
                        y = 318 + i*53
                        d.rounded_rectangle((65, y, 71, y+38), 3, fill=LIME if i == 0 else ORANGE)
                        d.text((85, y), item["name"], font=font(22, mono=True), fill=TEXT)
                        d.text((430, y+3), " / ".join(item["reasons"]), font=font(18), fill=MUTED)
                else:
                    d.text((65, 324), "No matching skills.", font=font(25, bold=True), fill=TEXT)
                    d.text((65, 365), "A simple question needs no skill recommendation.",
                           font=font(20), fill=MUTED)
        d.text((42, 527), "Synthetic catalog  /  Actual CLI output", font=font(15, mono=True), fill=MUTED)
        frames.append(im)
        durations.append(0)

    for i, (prompt, result) in enumerate(examples):
        title = ["01 / ROUTE A TASK", "02 / SKIP UNNECESSARY SKILLS"][i]
        for n in (0, len(prompt)//2, len(prompt)):
            frame(title, prompt[:n])
            durations[-1] = 400
        frame(title, prompt, result["recommendations"])
        durations[-1] = 3600 if i == 0 else 2900
    frame("03 / GET STARTED", final=True)
    durations[-1] = 3800
    palette = frames[-1].quantize(colors=128)
    indexed = [f.quantize(palette=palette, dither=Image.Dither.NONE) for f in frames]
    indexed[0].save(output, save_all=True, append_images=indexed[1:], duration=durations,
                    loop=0, optimize=True, disposal=2)
    frames[3].save(output.with_name("demo-tour-still.png"), optimize=True)


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--binary", required=True, type=Path)
    parser.add_argument("--output", type=Path, default=ROOT / "docs/demo-tour.gif")
    args = parser.parse_args()
    render(args.binary.resolve(strict=True), args.output)
