#!/usr/bin/env python3
"""Render launch artwork from a synthetic, isolated PilotSkill preview.

Requires Pillow and a built PilotSkill executable. No installed skills are read.
"""
import argparse
from pathlib import Path
import re
import subprocess
import tempfile

from PIL import Image, ImageDraw, ImageFont

ROOT = Path(__file__).resolve().parents[1]
INK = "#101922"
PANEL = "#182630"
LINE = "#31424c"
TEXT = "#f1f4ee"
MUTED = "#a7b5b7"
LIME = "#c6f36a"
ORANGE = "#ff9764"


def font(size, mono=False, bold=False):
    names = (["/System/Library/Fonts/Menlo.ttc", "/usr/share/fonts/truetype/dejavu/DejaVuSansMono.ttf"]
             if mono else ["/System/Library/Fonts/Supplemental/Arial Bold.ttf" if bold else
                           "/System/Library/Fonts/Supplemental/Arial.ttf",
                           "/usr/share/fonts/truetype/dejavu/DejaVuSans-Bold.ttf" if bold else
                           "/usr/share/fonts/truetype/dejavu/DejaVuSans.ttf"])
    for name in names:
        try:
            return ImageFont.truetype(name, size)
        except OSError:
            pass
    return ImageFont.load_default(size=size)


def mark(draw, x, y, scale=1):
    for points, color in [
        ([(0, 18), (23, 0), (40, 0), (17, 18)], LIME),
        ([(0, 30), (23, 12), (40, 12), (17, 30)], LIME),
        ([(0, 42), (23, 24), (40, 24), (17, 42)], ORANGE),
    ]:
        draw.polygon([(x + a * scale, y + b * scale) for a, b in points], fill=color)


def preview(binary):
    with tempfile.TemporaryDirectory() as tmp:
        root = Path(tmp) / ".agents/skills"
        for name, description in [
            ("diagnosing-bugs", "Diagnose bugs and investigate failing behavior"),
            ("tdd", "Write tests and regression tests using test driven development"),
            ("code-review", "Review code changes for bugs"),
        ]:
            folder = root / name
            folder.mkdir(parents=True)
            (folder / "SKILL.md").write_text(
                f"---\nname: {name}\ndescription: {description}\n---\nSynthetic example.\n")
        result = subprocess.run([str(binary), "--cwd", tmp, "--no-default-roots", "--root", str(root),
                                 "preview", "Diagnose the bug and write regression tests"],
                                check=True, capture_output=True, text=True)
        return result.stdout.replace(str(Path(tmp).resolve()), "/project").replace(tmp, "/project")


def social(output):
    scale = 2
    im = Image.new("RGB", (1280 * scale, 640 * scale), INK)
    d = ImageDraw.Draw(im)

    def box(xy, fill=None, outline=None, width=1, radius=0):
        coords = tuple(round(v * scale) for v in xy)
        if radius:
            d.rounded_rectangle(coords, radius * scale, fill=fill, outline=outline, width=width * scale)
        else:
            d.rectangle(coords, fill=fill, outline=outline, width=width * scale)

    def label(x, y, value, size, color, mono=False, bold=False):
        d.text((x * scale, y * scale), value, font=font(size * scale, mono, bold), fill=color)

    mark(d, 58 * scale, 49 * scale, 1.05 * scale)
    label(118, 51, "PilotSkill", 34, TEXT, bold=True)
    label(66, 166, "CODEX  /  SKILL ORCHESTRATION", 16, LIME, mono=True)
    label(60, 208, "Find the right", 69, TEXT, bold=True)
    label(60, 285, "skills for Codex.", 69, TEXT, bold=True)
    label(66, 391, "An automatic skill picker with", 26, MUTED)
    label(66, 426, "local, explainable recommendations.", 26, MUTED)
    box((710, 140, 1215, 481), PANEL, LINE, 2, 18)
    box((711, 140, 1214, 189), "#202f39", radius=16)
    for i, color in enumerate([ORANGE, "#e9c46a", LIME]):
        d.ellipse(tuple(round(v * scale) for v in (736+i*22, 160, 746+i*22, 170)), fill=color)
    label(822, 153, "pilot / preview", 17, MUTED, mono=True)
    label(738, 218, "$ pilotskill preview", 22, LIME, mono=True)
    label(738, 255, "  \"Diagnose the bug\"", 20, TEXT, mono=True)
    box((738, 311, 1186, 312), LINE)
    label(738, 331, "tdd", 24, TEXT, mono=True)
    label(738, 365, "  test development", 18, MUTED, mono=True)
    label(738, 405, "diagnosing-bugs", 24, TEXT, mono=True)
    label(738, 438, "  debugging", 18, MUTED, mono=True)
    box((65, 540, 1215, 541), LINE)
    label(66, 562, "OPEN SOURCE   /   LOCAL FIRST   /   MIT", 17, MUTED, mono=True)
    label(1004, 562, "bybyKD / PILOTSKILL", 15, LIME, mono=True)
    im.resize((1280, 640), Image.Resampling.LANCZOS).save(output, optimize=True)


def demo(binary, output):
    raw = preview(binary)
    entries = re.findall(r"^([a-z0-9-]+) \[explicit\] .*\n  (.+)$", raw, re.MULTILINE)
    if len(entries) < 2:
        raise RuntimeError("Preview did not return the expected synthetic recommendations")
    size = (1000, 540)
    frames = []

    def frame(command, results):
        im = Image.new("RGB", size, INK)
        d = ImageDraw.Draw(im)
        mark(d, 42, 28, .8)
        d.text((85, 25), "PilotSkill", font=font(27, bold=True), fill=TEXT)
        d.text((760, 35), "LOCAL  /  PREVIEW", font=font(15, mono=True), fill=LIME)
        d.rounded_rectangle((32, 90, 968, 510), 18, fill=PANEL, outline=LINE, width=2)
        d.line((33, 137, 967, 137), fill=LINE, width=2)
        for i, color in enumerate([ORANGE, "#e9c46a", LIME]):
            d.ellipse((53+22*i, 109, 64+22*i, 120), fill=color)
        d.text((135, 105), "Terminal", font=font(17, mono=True), fill=MUTED)
        d.text((55, 157), "$ " + command, font=font(19, mono=True), fill=LIME)
        if results:
            d.text((55, 208), "Recommended skills", font=font(17, mono=True), fill=MUTED)
            for i, (name, reason) in enumerate(entries[:3]):
                y = 246 + 75*i
                d.rounded_rectangle((55, y, 62, y+48), 3, fill=LIME if i == 0 else ORANGE)
                d.text((78, y), name, font=font(23, mono=True), fill=TEXT)
                d.text((78, y+32), reason, font=font(17, mono=True), fill=MUTED)
            d.text((55, 471), "Estimated context: " + raw.strip().splitlines()[-1].split(": ", 1)[-1],
                   font=font(15, mono=True), fill=MUTED)
        return im

    command = 'pilotskill preview "Diagnose the bug and write regression tests"'
    for part in (command[:11], command[:28], command[:47], command):
        frames.append(frame(part, False))
    frames.append(frame(command, True))
    frames[-1].save(output.with_name("demo-still.png"), optimize=True)
    palette = frames[-1].quantize(colors=128)
    indexed = [f.quantize(palette=palette, dither=Image.Dither.NONE) for f in frames]
    indexed[0].save(output, save_all=True, append_images=indexed[1:], loop=0,
                    duration=[450, 500, 550, 450, 4200], optimize=True, disposal=2)


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--binary", required=True, type=Path)
    args = parser.parse_args()
    binary = args.binary.resolve(strict=True)
    social(ROOT / "docs/social-preview.png")
    demo(binary, ROOT / "docs/demo.gif")


if __name__ == "__main__":
    main()
