"""Enforce zero @macro.com literals across source, tests, fixtures, .sqlx, and config.

All legacy @macro.com addresses have been migrated to @rox.one; the grandfathered
baseline is zero ({}) and must remain empty.
"""

import os
import re
import subprocess
import sys
from collections import Counter

# Skip documentation Markdown, archived patches, snapshots, dependency
# lockfiles, and the rule's own literals. Runtime Markdown is scanned.
EXCLUDED = (
    "docs/**/*.md",
    "docs/**/*.mdx",
    "apps/docs/**/*.md",
    "apps/docs/**/*.mdx",
    "postmortems/**/*.md",
    "postmortems/**/*.mdx",
    "**/README.md",
    "**/AGENTS.md",
    "**/CLAUDE.md",
    "CODING.md",
    "CONTRIBUTING.md",
    "tooling/scripts/crate_moves/hex_splits/*.patch",
    "**/*.snap",
    "**/*.lock",
    "**/package-lock.json",
    "**/pnpm-lock.yaml",
    "checks/checks/python/rox_email_domain.py",
    "checks/tests/test_rox_email_domain.py",
    "tooling/rox_rebrand/**/*.py",
    "tooling/rox_verify/**/*.py",
)

# Zero grandfathered @macro.com files allowed anywhere in the repository.
BASELINE: dict[str, int] = {}

# Git emits a NUL after the path and a newline after each match.
MATCH_PATH = re.compile(rb"([^\0]+)\0[^\n]+\n")


def match_counts() -> Counter[str]:
    result = subprocess.run(
        [
            "git", "grep", "--threads=8", "--no-color", "--no-line-number",
            "--null", "-H",
            "--only-matching", "--fixed-strings", "--ignore-case", "-I",
            "-e", "@macro.com", "--",
            *(f":(exclude,glob){pattern}" for pattern in EXCLUDED),
        ],
        stdout=subprocess.PIPE,
    )
    if result.returncode not in (0, 1):
        result.check_returncode()

    return Counter(map(os.fsdecode, MATCH_PATH.findall(result.stdout)))


def main() -> int:
    counts = match_counts()
    failed = False
    for path in sorted(counts.keys() | BASELINE.keys()):
        count = counts[path]
        allowed = BASELINE.get(path, 0)
        if count > allowed:
            print(
                f"{path}: @macro.com count is {count} "
                f"({count - allowed:+d} vs baseline of {allowed}); use real feature flags to do this"
            )
            failed = True
        elif count < allowed:
            action = f"lower it to {count}" if count else "remove it"
            print(f"{path}: stale @macro.com baseline of {allowed}; {action}")
            failed = True
    return int(failed)


if __name__ == "__main__":
    sys.exit(main())
