#!/usr/bin/env python3
# SPDX-License-Identifier: MIT
"""Check the Markdown inventory and repository templates using only Python's standard library."""
from collections import defaultdict
from pathlib import Path
import re
import subprocess
from urllib.parse import unquote, urlsplit

ROOT = Path(__file__).resolve().parents[1]
LINKS = re.compile(r'\]\(([^\s)]+)\)|\b(?:src|srcset)="([^"\s]+)"')
HEADING = re.compile(r"^#{1,6}\s+(.+?)\s*#*\s*$")


def markdown_sections(path):
    headings = set()
    seen = defaultdict(int)
    fence = None
    content = []
    for number, line in enumerate(path.read_text(encoding="utf-8").splitlines(), start=1):
        marker = re.match(r"^ {0,3}(`{3,}|~{3,})", line)
        if marker:
            token = marker[1]
            if fence is None:
                fence = token
            elif token.startswith(fence):
                fence = None
            continue
        if fence is not None:
            continue
        content.append((number, line))
        match = HEADING.match(line)
        if match:
            title = re.sub(r"\[([^\]]+)\]\([^)]+\)", r"\1", match[1])
            base = re.sub(r"[^\w\- ]", "", title.lower()).replace(" ", "-")
            suffix = seen[base]
            seen[base] += 1
            headings.add(f"{base}-{suffix}" if suffix else base)
        headings.update(re.findall(r'\bid="([^"]+)"', line))
    return content, headings, fence


def main():
    files = subprocess.check_output(
        ["git", "ls-files", "-z", "--cached", "--others", "--exclude-standard", "*.md"],
        cwd=ROOT,
    ).decode().split("\0")
    markdown = {ROOT / name for name in files if name}
    sections = {path: markdown_sections(path) for path in markdown}
    errors = []
    for path, (lines, _, fence) in sorted(sections.items()):
        relative = path.relative_to(ROOT)
        if fence:
            errors.append(f"{relative}: unclosed Markdown fence")
        for number, line in lines:
            for match in LINKS.finditer(line):
                address = urlsplit(match[1] or match[2])
                if address.scheme or address.netloc:
                    continue
                target = (path.parent / unquote(address.path)).resolve() if address.path else path
                if not target.is_relative_to(ROOT) or not target.exists():
                    errors.append(f"{relative}:{number}: missing local target {target}")
                elif address.fragment and target in sections:
                    if unquote(address.fragment) not in sections[target][1]:
                        errors.append(f"{relative}:{number}: missing anchor {address.fragment} in {target.relative_to(ROOT)}")

    for name in ("LICENSE", "NOTICE.md", ".editorconfig", ".github/CODEOWNERS",
                 ".github/PULL_REQUEST_TEMPLATE.md", ".github/ISSUE_TEMPLATE/bug.yml",
                 ".github/ISSUE_TEMPLATE/feature.yml", ".github/workflows/verify.yml"):
        if not (ROOT / name).is_file():
            errors.append(f"{name}: missing repository metadata")
    if errors:
        raise SystemExit("\n".join(errors))
    print(f"Checked {len(markdown)} Markdown files and repository metadata.")


if __name__ == "__main__":
    main()
