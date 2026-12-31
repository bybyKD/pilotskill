#!/usr/bin/env python3
"""Render the original PilotSkill routing illustration as a self-contained SVG."""
from math import cos, sin, pi, sqrt
from pathlib import Path

ROOT = Path(__file__).resolve().parents[1]
COLORS = ["#293b39", "#354941", "#465b48", "#627950", "#84975a",
          "#a6b85e", "#c7d969", "#e6e784", "#f3c66b", "#ff9a59", "#ff784a"]


def project(x, y, z):
    # Rotate a sphere into an oblique view.
    x, z = x * cos(.45) + z * sin(.45), -x * sin(.45) + z * cos(.45)
    y, z = y * cos(.32) - z * sin(.32), y * sin(.32) + z * cos(.32)
    return 320 + 224 * x, 303 + 224 * y, z


def render():
    groups = [[] for _ in COLORS]
    # Equal-area Fibonacci points keep the dot density consistent at the poles.
    count = 5800
    golden = pi * (3 - sqrt(5))
    for i in range(count):
        y = 1 - 2 * (i + .5) / count
        r = sqrt(1 - y * y)
        x, z = cos(i * golden) * r, sin(i * golden) * r
        px, py, depth = project(x, y, z)
        light = max(0, min(.999, .22 + .34 * depth + .32 * x - .16 * y))
        color = int(light * len(COLORS))
        radius = .75 + .8 * max(0, depth)
        groups[color].append(f'<circle cx="{px:.1f}" cy="{py:.1f}" r="{radius:.1f}"/>')
    dots = "\n".join(f'<g fill="{color}">{"".join(group)}</g>' for color, group in zip(COLORS, groups))
    return f'''<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 640 610" role="img" aria-labelledby="title desc">
<title id="title">Skill routing sphere</title>
<desc id="desc">A dotted sphere with orbital paths connecting task, skill and recommendation nodes.</desc>
<defs>
  <radialGradient id="glow"><stop stop-color="#9da34e" stop-opacity=".20"/><stop offset="1" stop-color="#9da34e" stop-opacity="0"/></radialGradient>
  <linearGradient id="orbit" x1="0" y1="0" x2="1" y2="1"><stop stop-color="#d9e77a" stop-opacity=".15"/><stop offset=".5" stop-color="#e4c16b" stop-opacity=".8"/><stop offset="1" stop-color="#ff8755" stop-opacity=".2"/></linearGradient>
  <filter id="blur"><feGaussianBlur stdDeviation="5"/></filter>
</defs>
<circle cx="320" cy="303" r="290" fill="url(#glow)"/>
<g fill="none" stroke="#70806a" stroke-opacity=".25">
  <circle cx="320" cy="303" r="244" stroke-dasharray="2 8"/>
  <ellipse cx="320" cy="303" rx="278" ry="103" transform="rotate(-28 320 303)"/>
  <ellipse cx="320" cy="303" rx="266" ry="123" transform="rotate(35 320 303)"/>
</g>
{dots}
<g fill="none" stroke="url(#orbit)" stroke-width="1.4">
  <ellipse cx="320" cy="303" rx="278" ry="103" transform="rotate(-28 320 303)"/>
  <ellipse cx="320" cy="303" rx="266" ry="123" transform="rotate(35 320 303)"/>
</g>
<path d="M108 344 Q200 188 307 252 T530 232" fill="none" stroke="#d6ef74" stroke-width="2" stroke-dasharray="4 7"/>
<g fill="#d2f477" filter="url(#blur)" opacity=".7"><circle cx="108" cy="344" r="7"/><circle cx="307" cy="252" r="7"/><circle cx="530" cy="232" r="7"/></g>
<g fill="#d2f477" stroke="#18211b" stroke-width="2"><circle cx="108" cy="344" r="5"/><circle cx="307" cy="252" r="5"/><circle cx="530" cy="232" r="5"/></g>
<g fill="#111b20" stroke="#697a53" stroke-width="1">
  <rect x="53" y="362" width="91" height="29" rx="7"/>
  <rect x="276" y="208" width="65" height="29" rx="7"/>
  <rect x="493" y="247" width="94" height="29" rx="7"/>
</g>
<g fill="#e5edc1" font-family="monospace" font-size="12" text-anchor="middle">
  <text x="98" y="381">task</text><text x="309" y="227">skill</text><text x="540" y="266">route</text>
</g>
</svg>'''


if __name__ == "__main__":
    (ROOT / "docs/orbit.svg").write_text(render())
