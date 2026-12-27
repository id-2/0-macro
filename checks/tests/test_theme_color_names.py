"""theme_color_names fails on a color that shadows a utility keyword, and only in @theme."""

import sys
import unittest
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent.parent / "checks" / "python"))

from theme_color_names import reserved_colors  # noqa: E402


class ThemeColorNames(unittest.TestCase):
    def test_rejects_a_reserved_name_in_any_theme_block(self) -> None:
        css = "@theme {\n  --color-ink: red;\n}\n@theme inline {\n  --color-inset: red;\n}\n"
        self.assertEqual(reserved_colors(css), ["--color-inset"])

    def test_allows_the_variable_outside_theme_and_longer_names(self) -> None:
        css = (
            "[data-layer] {\n  --color-inset: red;\n}\n"
            "@theme {\n  --background-color-inset: var(--color-inset);\n"
            "  --color-inset-muted: red;\n}\n"
        )
        self.assertEqual(reserved_colors(css), [])


if __name__ == "__main__":
    unittest.main()
