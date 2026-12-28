"""Keep admission rules in sync across the API, CLI, database seed and web app."""

import argparse
import json
import re
import sys
from pathlib import Path

REGISTRY = Path("tooling/rox_namespace/protected.json")
RUST = Path("crates/types/ids/rox_user_id/src/handle/claim_names.rs")
WEB = Path("apps/web/src/lib/core/constant/reserved-handles.generated.ts")
NOTICE = "// Generated from tooling/rox_namespace/protected.json. Run rox_namespace.py --write.\n"


def claim_names(names: list[str]) -> list[str]:
    if not names or names != sorted(set(names)):
        raise ValueError("expected a sorted list of unique system names")
    for name in names:
        if not re.fullmatch(r"[a-z0-9._-]{1,255}", name) or name == "__proto__":
            raise ValueError(f"unsafe or noncanonical name: {name!r}")
    return [
        name
        for name in names
        if 3 <= len(name) <= 32
        and not name.startswith(".")
        and not name.endswith(".")
        and ".." not in name
    ]


def generate(names: list[str]) -> dict[Path, str]:
    rust = "".join(f'    "{name}",\n' for name in names)
    web = "".join(f"  '{name}',\n" for name in names)
    return {
        RUST: NOTICE
        + "/// Sorted, syntactically valid handles closed to new claims.\n"
        + "pub const RESERVED_HANDLES: &[&str] = &[\n"
        + rust
        + "];\n",
        WEB: NOTICE
        + "const protectedNames = [\n"
        + web
        + "];\n\n"
        + "export const RESERVED_HANDLES = Object.fromEntries<true>(\n"
        + "  protectedNames.map((name) => [name, true])\n"
        + ");\n",
    }


def main(write: bool = False) -> int:
    names = claim_names(json.loads(REGISTRY.read_text()))
    failed = False
    for path, content in generate(names).items():
        if write:
            path.parent.mkdir(parents=True, exist_ok=True)
            path.write_text(content)
        elif not path.is_file() or path.read_text() != content:
            print(f"{path}: run python3 checks/checks/python/rox_namespace.py --write")
            failed = True
    return int(failed)


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--write", action="store_true")
    sys.exit(main(parser.parse_args().write))
