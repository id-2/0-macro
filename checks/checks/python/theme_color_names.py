"""No theme color is named like a keyword of a Tailwind utility.

Tailwind makes every `--color-<name>` in `@theme` a value of `ring-*`, `bg-*`
and the other color utilities. A color named `inset` therefore turns
`ring-inset`, which only moves a ring inside its box, into a ring of that
color. Focus rings then disappear into the surface they are drawn on.

Expose such a color to the one utility that needs it instead, for example
`--background-color-inset`.
"""

import re
import sys
from pathlib import Path

STYLESHEETS = (
    Path("apps/web/src/index.css"),
    Path("apps/marketing/src/styles/site-ui.css"),
)
RESERVED = ("inset",)

THEME_BLOCK = re.compile(r"@theme\b[^{]*\{(.*?)^\}", re.DOTALL | re.MULTILINE)
RESERVED_COLOR = re.compile(rf"--color-(?:{'|'.join(RESERVED)})\s*:")


def reserved_colors(css: str) -> list[str]:
    """The theme colors in a stylesheet that shadow a utility keyword."""
    return [
        match.group().rstrip(": ")
        for block in THEME_BLOCK.findall(css)
        for match in RESERVED_COLOR.finditer(block)
    ]


def main() -> int:
    failed = False
    for path in STYLESHEETS:
        for name in reserved_colors(path.read_text()):
            print(
                f"{path}: {name} in @theme changes what a Tailwind utility "
                "means; declare it outside @theme and expose it as "
                "--background-color-*"
            )
            failed = True
    return 1 if failed else 0


if __name__ == "__main__":
    sys.exit(main())
