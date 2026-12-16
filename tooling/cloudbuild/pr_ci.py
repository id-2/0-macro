"""Run the `PR CI` workflow of one pull request outside GitHub Actions.

`act` runs the generated workflows as they are, so the checks and the rules for
choosing them stay in `xtask_workflows`. Only the parts that talk to GitHub go:
the request label, the commit status and the gate job. This process's exit code
takes the gate's place. Run from the checked-out merge commit of the pull request.
"""

import json
import os
import re
import subprocess
import sys
import urllib.request
from pathlib import Path

import yaml

REPOSITORY = "id-2/0-macro"
# Hosted runner label -> image. A job on any other label (macOS, Windows) is skipped.
PLATFORMS = {"ubuntu-latest": "catthehacker/ubuntu:act-latest"}


class Loader(yaml.SafeLoader):
    """YAML 1.2 booleans: the 1.1 rules read the `on` key as `True`."""


BOOL = "tag:yaml.org,2002:bool"
Loader.yaml_implicit_resolvers = {
    first: [rule for rule in rules if rule[0] != BOOL]
    for first, rules in yaml.SafeLoader.yaml_implicit_resolvers.items()
}
Loader.add_implicit_resolver(BOOL, re.compile("^(true|false)$"), list("tf"))


def without_github(workflow: dict) -> dict:
    """`PR CI` without the steps that need a token for this repository."""
    start = workflow["jobs"]["start"]
    start["steps"] = [step for step in start["steps"] if step.get("id") != "take"]
    for step in start["steps"]:
        step.pop("if", None)
    # Without a token the path filter compares commits, so it needs the files.
    start["steps"].insert(0, {"uses": "actions/checkout@df4cb1c069e1874edd31b4311f1884172cec0e10"})
    start["outputs"]["run"] = "true"
    del workflow["jobs"]["gate"]
    return workflow


def unsupported_jobs(workflow: dict, root: Path) -> list[str]:
    """Jobs `act` skips because no image stands in for their runner."""
    skipped = []
    for call in workflow["jobs"].values():
        if "uses" not in call:
            continue
        called = yaml.load((root / call["uses"]).read_text(), Loader)
        for name, job in called["jobs"].items():
            if str(job.get("runs-on")) not in PLATFORMS:
                skipped.append(f"{call['name']} / {job.get('name', name)} ({job.get('runs-on')})")
    return skipped


def git(*args: str) -> str:
    return subprocess.run(["git", *args], check=True, capture_output=True, text=True).stdout.strip()


def pull_request(number: str) -> dict:
    url = f"https://api.github.com/repos/{REPOSITORY}/pulls/{number}"
    with urllib.request.urlopen(url, timeout=30) as response:
        return json.load(response)


def main() -> int:
    number, work = sys.argv[1], Path(sys.argv[2])
    root = Path.cwd()
    pull = pull_request(number)
    if git("rev-parse", "HEAD^2") != pull["head"]["sha"]:
        sys.exit("The merge commit is older than the last push. Start the build again.")
    # GitHub keeps the base the pull request was opened on; the merge commit has the real one.
    pull["base"]["sha"] = git("rev-parse", "HEAD^1")

    workflow = yaml.load((root / ".github/workflows/pr-ci.yml").read_text(), Loader)
    for job in unsupported_jobs(workflow, root):
        print(f"Not run here if the pull request needs it: {job}", flush=True)

    event = {
        "action": "labeled",
        "label": {"name": "run-ci"},
        "number": int(number),
        "pull_request": pull,
        "repository": pull["base"]["repo"],
    }
    (work / "event.json").write_text(json.dumps(event))
    (work / "pr-ci.yml").write_text(yaml.safe_dump(without_github(workflow), sort_keys=False))
    command = ["act", "pull_request", "--rm"]
    command += ["--workflows", str(work / "pr-ci.yml"), "--eventpath", str(work / "event.json")]
    command += ["--concurrent-jobs", os.environ.get("CI_JOBS", "6")]
    for label, image in PLATFORMS.items():
        command += ["--platform", f"{label}={image}"]
    return subprocess.run(command + sys.argv[3:]).returncode


if __name__ == "__main__":
    sys.exit(main())
