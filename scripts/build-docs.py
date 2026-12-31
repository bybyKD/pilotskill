#!/usr/bin/env python3
"""Build the static PilotSkill website from the small Markdown subset in site-docs/."""
import argparse
import html
import json
from pathlib import Path
import re
import unicodedata

ROOT = Path(__file__).resolve().parents[1]
SOURCE = ROOT / "site-docs"
OUTPUT = ROOT / "docs"
TOKEN = re.compile(r"(\x60[^\x60]+\x60|\*\*[^*]+\*\*|\[[^\]]+\]\([^)]+\))")


def inline(text):
    parts = []
    for token in TOKEN.split(text):
        if token.startswith("\x60") and token.endswith("\x60"):
            parts.append("<code>" + html.escape(token[1:-1]) + "</code>")
        elif token.startswith("**") and token.endswith("**"):
            parts.append("<strong>" + html.escape(token[2:-2]) + "</strong>")
        elif match := re.fullmatch(r"\[([^\]]+)\]\(([^)]+)\)", token):
            label, target = match.groups()
            if re.match(r"(?i)^[a-z][a-z0-9+.-]*:", target) and not target.startswith("https://"):
                raise ValueError(f"Unsupported link: {target}")
            parts.append(f'<a href="{html.escape(target, quote=True)}">{html.escape(label)}</a>')
        else:
            parts.append(html.escape(token))
    return "".join(parts)


def slugify(text):
    text = unicodedata.normalize("NFKD", text).encode("ascii", "ignore").decode().lower()
    return re.sub(r"[^a-z0-9]+", "-", text).strip("-")


def markdown(source):
    """Render headings, paragraphs, lists, fenced code and inline links/code."""
    lines = source.splitlines()
    output, headings, paragraph, items = [], [], [], []
    list_kind = None

    def flush():
        nonlocal list_kind
        if paragraph:
            output.append("<p>" + inline(" ".join(paragraph)) + "</p>")
            paragraph.clear()
        if items:
            output.append(f"<{list_kind}>" + "".join("<li>" + inline(i) + "</li>" for i in items) + f"</{list_kind}>")
            items.clear()
            list_kind = None

    i = 0
    while i < len(lines):
        line = lines[i].strip()
        if line in (":::note", ":::warning"):
            flush()
            kind = line[3:]
            content = []
            i += 1
            while i < len(lines) and lines[i].strip() != ":::":
                content.append(lines[i].strip())
                i += 1
            if i == len(lines):
                raise ValueError("Unclosed callout")
            label = "Good to know" if kind == "note" else "Before you continue"
            output.append(f'<aside class="callout {kind}"><strong>{label}</strong><p>' +
                          inline(" ".join(content)) + '</p></aside>')
        elif line.startswith("~~~"):
            flush()
            language = re.sub(r"[^a-zA-Z0-9_-]", "", line[3:])
            code = []
            i += 1
            while i < len(lines) and lines[i].strip() != "~~~":
                code.append(lines[i])
                i += 1
            if i == len(lines):
                raise ValueError("Unclosed code fence")
            output.append('<div class="code-block"><div class="code-head"><span>' +
                          html.escape(language or "text") +
                          '</span><button type="button" data-code-copy>Copy</button></div><pre><code>' +
                          html.escape("\n".join(code)) + '</code></pre><span class="code-status" role="status"></span></div>')
        elif match := re.match(r"^(#{2,3}) (.+)$", line):
            flush()
            level, title = len(match[1]), match[2]
            anchor = slugify(title)
            if not anchor or any(h["id"] == anchor for h in headings):
                raise ValueError(f"Duplicate or empty heading: {title}")
            headings.append({"id": anchor, "title": title, "level": level})
            output.append(f'<h{level} id="{anchor}">{inline(title)} <a class="anchor" href="#{anchor}" aria-label="Link to {html.escape(title, quote=True)}">#</a></h{level}>')
        elif match := re.match(r"^(-|[0-9]+\.) (.+)$", line):
            kind = "ul" if match[1] == "-" else "ol"
            if paragraph or (list_kind and kind != list_kind):
                flush()
            list_kind = kind
            items.append(match[2])
        elif not line:
            flush()
        else:
            if items:
                flush()
            paragraph.append(line)
        i += 1
    flush()
    return "\n".join(output), headings


def fill(template, values):
    # Templates may include other partials with root-relative placeholders.
    for _ in range(4):
        updated = re.sub(r"\{\{([a-z_]+)\}\}", lambda m: values.get(m[1], m[0]), template)
        if updated == template:
            break
        template = updated
    if re.search(r"\{\{[a-z_]+\}\}", template):
        raise ValueError("Unresolved template placeholder")
    return template


def sidebar(pages, current):
    groups = []
    for page in pages:
        if not groups or groups[-1][0] != page["group"]:
            groups.append((page["group"], []))
        active = ' aria-current="page"' if page["slug"] == current else ""
        groups[-1][1].append(f'<a href="{page["slug"]}.html"{active}>{html.escape(page["title"])}</a>')
    return '<nav class="guide-nav" aria-label="Guides">' + "".join(
        '<div><p>' + html.escape(group) + '</p>' + "".join(links) + '</div>'
        for group, links in groups) + '</nav>'


def build():
    pages = json.loads((SOURCE / "navigation.json").read_text())
    header = (SOURCE / "header.html").read_text()
    search = (SOURCE / "search.html").read_text()
    layout = (SOURCE / "layout.html").read_text()
    examples = json.loads((SOURCE / "examples.json").read_text())
    sample = examples[0]
    skills = "".join(
        '<li><strong>' + html.escape(skill["name"]) + '</strong><span>' +
        html.escape(", ".join(skill["reasons"])) + '</span></li>'
        for skill in sample["recommendations"]
    )
    generated = {}
    index = []
    generated["index.html"] = fill((SOURCE / "home.html").read_text(), {
        "header": header, "search": search, "root": "", "docs_current": "",
        "sample_prompt": html.escape(sample["prompt"]), "sample_skills": skills,
        "sample_estimate": html.escape(str(sample["estimated_tokens"])),
    })
    for n, page in enumerate(pages):
        slug = page["slug"]
        raw = (SOURCE / "pages" / (slug + ".md")).read_text()
        body, headings = markdown(raw)
        toc = '<nav>' + "".join(
            f'<a href="#{h["id"]}">{html.escape(h["title"])}</a>'
            for h in headings if h["level"] == 2) + '</nav>'
        adjacent = []
        for pos, label in ((n - 1, "Previous"), (n + 1, "Next")):
            if 0 <= pos < len(pages):
                dest = pages[pos]
                adjacent.append(f'<a href="{dest["slug"]}.html"><span>{label}</span><strong>{html.escape(dest["title"])}</strong></a>')
        filename = slug + ".html"
        values = {
            "root": "../", "header": header, "search": search, "docs_current": 'aria-current="page"',
            "title": html.escape(page["title"]), "description": html.escape(page["description"], quote=True),
            "group": html.escape(page["group"]), "filename": filename, "body": body,
            "sidebar": sidebar(pages, slug), "toc": toc, "adjacent": "".join(adjacent),
        }
        generated["docs/" + filename] = fill(layout, values)
        index.append({"title": page["title"], "group": page["group"], "description": page["description"],
                      "keywords": page["keywords"], "path": "docs/" + filename,
                      "headings": [{"title": h["title"], "id": h["id"]} for h in headings],
                      "text": re.sub(r"\s+", " ", raw)})
    generated["search-index.js"] = "window.PILOTSKILL_DOCS = " + json.dumps(index, ensure_ascii=True, separators=(",", ":")) + ";\n"
    generated["examples.js"] = "window.PILOTSKILL_EXAMPLES = " + json.dumps(examples, ensure_ascii=True, separators=(",", ":")) + ";\n"
    base = "https://bybykd.github.io/pilotskill/"
    locations = [base] + [base + "docs/" + page["slug"] + ".html" for page in pages]
    generated["sitemap.xml"] = ('<?xml version="1.0" encoding="UTF-8"?>\n'
        '<urlset xmlns="http://www.sitemaps.org/schemas/sitemap/0.9">\n' +
        "".join("  <url><loc>" + html.escape(url) + "</loc></url>\n" for url in locations) +
        '</urlset>\n')
    generated["robots.txt"] = "User-agent: *\nAllow: /\nSitemap: " + base + "sitemap.xml\n"
    return generated


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--check", action="store_true", help="Fail when generated files differ")
    args = parser.parse_args()
    changed = []
    for name, content in build().items():
        path = OUTPUT / name
        if not path.exists() or path.read_text() != content:
            changed.append(name)
            if not args.check:
                path.parent.mkdir(parents=True, exist_ok=True)
                path.write_text(content)
    if args.check and changed:
        raise SystemExit("Regenerate the website: " + ", ".join(changed))
    print(f"{'Checked' if args.check else 'Built'} website ({len(changed)} changed files).")


if __name__ == "__main__":
    main()
