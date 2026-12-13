#!/usr/bin/env python3
"""Generate categorized Markdown release notes from conventional emoji commits."""

from __future__ import annotations

import argparse
import datetime
import re
import subprocess
import sys
from pathlib import Path

# Matches:
#   "✨ feat(ui): add foo"
#   "feat(ui): ✨ add foo"
#   "🐛 fix: handle bar"
CONVENTIONAL_STRICT_RE = re.compile(
    r"^(?:(?P<pre_emoji>[^\w\s/()-]+)\s+)?"
    r"(?P<ctype>feat|fix|chore|docs|refactor|perf|style|test|build|ci|revert)"
    r"(?:\((?P<scope>[^)]+)\))?!?"
    r":\s*(?P<desc>.+)$",
    re.IGNORECASE,
)

NOREPLY_RE = re.compile(r"^(?:\d+\+)?([^@]+)@users\.noreply\.github\.com$", re.IGNORECASE)


def run_git(*args: str) -> str:
    proc = subprocess.run(
        ["git", *args],
        capture_output=True,
        text=True,
        encoding="utf-8",
        errors="replace",
        check=False,
    )
    if proc.returncode != 0:
        return ""
    return proc.stdout.strip()


def find_previous_tag(current_tag: str) -> str | None:
    head_sha = run_git("rev-parse", "HEAD")
    raw_tags = run_git("tag", "--merged", "HEAD", "--sort=-v:refname")
    if not raw_tags:
        return None

    is_current_prerelease = "-" in current_tag
    for tag in raw_tags.splitlines():
        tag = tag.strip()
        if not tag or tag == current_tag:
            continue
        tag_sha = run_git("rev-list", "-n", "1", tag)
        if tag_sha == head_sha:
            continue
        # For stable releases, skip pre-release tags when looking for the previous tag?
        # Keep the immediately preceding tag (including pre-releases) if it's the latest reachable tag,
        # matching `v1.1.0-beta.2...v1.1.0` style.
        if is_current_prerelease or True:
            return tag
    return None


def resolve_handle(author_name: str, author_email: str) -> str:
    m = NOREPLY_RE.match(author_email.strip())
    if m:
        return m.group(1)
    cleaned = author_name.strip().replace(" ", "")
    return cleaned or "unknown"


def parse_commits(prev_tag: str | None) -> list[tuple[str, str, str, str, str]]:
    rev_range = f"{prev_tag}..HEAD" if prev_tag else "HEAD"
    fmt = "%H%x1f%h%x1f%s%x1f%an%x1f%ae"
    raw = run_git("log", rev_range, f"--format={fmt}")
    if not raw:
        return []
    commits: list[tuple[str, str, str, str, str]] = []
    for line in raw.splitlines():
        parts = line.split("\x1f")
        if len(parts) != 5:
            continue
        commits.append((parts[0], parts[1], parts[2], parts[3], parts[4]))
    return commits


def format_entry(
    full_sha: str,
    short_sha: str,
    subject: str,
    author_name: str,
    author_email: str,
    repo: str,
) -> tuple[str, str]:
    """Returns (bucket, formatted_markdown_line)."""
    handle = resolve_handle(author_name, author_email)
    commit_link = f"[`{short_sha}`](https://github.com/{repo}/commit/{full_sha})"

    m = CONVENTIONAL_STRICT_RE.match(subject.strip())
    if m:
        pre_emoji = (m.group("pre_emoji") or "").strip()
        ctype = m.group("ctype").lower()
        scope = (m.group("scope") or "").strip()
        desc = m.group("desc").strip()

        if ctype == "feat":
            bucket = "added"
        elif ctype == "fix":
            bucket = "fixed"
        else:
            bucket = "changed"

        # Avoid duplicating emoji if desc already starts with one
        if pre_emoji and not desc.startswith(pre_emoji):
            body = f"{pre_emoji} {desc}"
        else:
            body = desc

        if scope:
            line = f"- {commit_link} - **{scope}:** {body} *(by @{handle})*"
        else:
            line = f"- {commit_link} - {body} *(by @{handle})*"
        return bucket, line

    line = f"- {commit_link} - {subject.strip()} *(by @{handle})*"
    return "changed", line


def build_changelog(tag: str, repo: str, prev_tag: str | None) -> str:
    today = datetime.date.today().isoformat()
    commits = parse_commits(prev_tag)

    added: list[str] = []
    changed: list[str] = []
    fixed: list[str] = []

    for full_sha, short_sha, subject, author_name, author_email in commits:
        bucket, line = format_entry(
            full_sha, short_sha, subject, author_name, author_email, repo
        )
        if bucket == "added":
            added.append(line)
        elif bucket == "fixed":
            fixed.append(line)
        else:
            changed.append(line)

    sections: list[str] = [f"# Release {tag}\n*Generated on {today}*"]

    if added:
        sections.append("## 🚀 Added\n" + "\n".join(added))
    if changed:
        sections.append("## 🔄 Changed\n" + "\n".join(changed))
    if fixed:
        sections.append("## 🐛 Fixed\n" + "\n".join(fixed))

    if prev_tag:
        sections.append(
            f"**Full Diff Comparison**: [{prev_tag}...{tag}]"
            f"(https://github.com/{repo}/compare/{prev_tag}...{tag})"
        )

    sections.append(
        "---\n\n"
        "### First Launch Notes (Unsigned Builds)\n"
        "- **Windows**: If SmartScreen appears, click **More info → Run anyway**.\n"
        "- **macOS**: Drag **Klipbox.app** to Applications, then run "
        "`xattr -cr /Applications/Klipbox.app` in Terminal (or allow in "
        "**System Settings → Privacy & Security → Open Anyway**).\n"
        "- **Linux**: Extract the `.tar.gz` and run `./klipbox` (optionally install "
        "`klipbox.desktop` to `~/.local/share/applications/`)."
    )

    return "\n\n".join(sections) + "\n"


def main() -> int:
    parser = argparse.ArgumentParser(description="Generate Klipbox GitHub Release changelog.")
    parser.add_argument("--tag", required=True, help="Release tag name (e.g. v0.19.0-rc.1)")
    parser.add_argument("--repo", default="0zul/klipbox", help="GitHub owner/repo")
    parser.add_argument("--prev-tag", default="", help="Optional previous tag override")
    parser.add_argument("--out", default="", help="Optional output markdown file path")
    args = parser.parse_args()

    prev_tag = args.prev_tag.strip() or find_previous_tag(args.tag)
    md = build_changelog(args.tag, args.repo, prev_tag)

    if args.out:
        Path(args.out).write_text(md, encoding="utf-8")
    else:
        sys.stdout.write(md)
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
