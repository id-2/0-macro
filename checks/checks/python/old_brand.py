"""The former product name appears only where the allowlist permits it.

`scripts/check-old-brand.sh` holds the rule and `docs/old-brand-allowlist.md`
the exceptions; this check makes every `PR CI` run call the script.
"""

import subprocess
import sys


def main() -> int:
    return subprocess.run(["bash", "scripts/check-old-brand.sh"]).returncode


if __name__ == "__main__":
    sys.exit(main())
