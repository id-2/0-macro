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
# Call in `PR CI` -> its jobs that cannot pass here, and why.
NOT_HERE = {
    "cloud-storage": {"doppler-config": "needs a Doppler token"},
    "web-app": {
        "android-native-check": "needs a GitHub token",
        "ios-native-check": "needs a GitHub token",
    },
    "observability-image": {"build-image": "needs KVM"},
    "rox-box-vm": {"vm-tests": "needs KVM"},
}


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


def split_calls(workflow: dict, root: Path) -> tuple[dict[str, dict], list[str]]:
    """Take the jobs that cannot run here out of `PR CI`.

    Returns the called workflows that lose only some of their jobs, as workflows
    of their own, and a line for every job left out.
    """
    cut, skipped = {}, []
    for call_id, call in list(workflow["jobs"].items()):
        if "uses" not in call:
            continue
        called = yaml.load((root / call["uses"]).read_text(), Loader)
        reasons = dict(NOT_HERE.get(call_id, {}))
        for job_id, reason in reasons.items():
            job = called["jobs"].pop(job_id)
            skipped.append(f"{call['name']} / {job.get('name', job_id)}: {reason}")
        for job_id, job in called["jobs"].items():
            if str(job.get("runs-on")) not in PLATFORMS:
                skipped.append(f"{call['name']} / {job.get('name', job_id)}: {job['runs-on']}")
        if reasons:
            # `act` reads a called workflow from the repository, so a changed copy
            # cannot stay a call.
            del workflow["jobs"][call_id]
            if called["jobs"]:
                cut[call_id] = called | {"name": call["name"], "on": workflow["on"]}
    return cut, skipped


def git(*args: str) -> str:
    return subprocess.run(["git", *args], check=True, capture_output=True, text=True).stdout.strip()


def pull_request(number: str) -> dict:
    url = f"https://api.github.com/repos/{REPOSITORY}/pulls/{number}"
    with urllib.request.urlopen(url, timeout=30) as response:
        return json.load(response)


def act(event_name: str, event: dict, workflows: dict[str, dict], work: Path, args: list[str]) -> int:
    """Run `workflows` for one event and return `act`'s exit code."""
    (work / "event.json").write_text(json.dumps(event))
    directory = work / "workflows"
    directory.mkdir(exist_ok=True)
    for name, content in workflows.items():
        (directory / f"{name}.yml").write_text(yaml.safe_dump(content, sort_keys=False))

    command = ["act", event_name, "--rm"]
    command += ["--workflows", str(directory), "--eventpath", str(work / "event.json")]
    command += ["--concurrent-jobs", os.environ.get("CI_JOBS", "6")]
    # All jobs share this machine's 32 GB; one Vitest worker per core runs out of it.
    command += ["--env", "VITEST_MAX_WORKERS=6"]
    for label, image in PLATFORMS.items():
        command += ["--platform", f"{label}={image}"]
    return subprocess.run(command + args).returncode


def main() -> int:
    number, work = sys.argv[1], Path(sys.argv[2])
    root = Path.cwd()
    pull = pull_request(number)
    if git("rev-parse", "HEAD^2") != pull["head"]["sha"]:
        sys.exit("The merge commit is older than the last push. Start the build again.")
    # GitHub keeps the base the pull request was opened on; the merge commit has the real one.
    pull["base"]["sha"] = git("rev-parse", "HEAD^1")

    workflow = yaml.load((root / ".github/workflows/pr-ci.yml").read_text(), Loader)
    cut, skipped = split_calls(workflow, root)
    for job in skipped:
        print(f"Not run here if the pull request needs it: {job}", flush=True)

    event = {
        "action": "labeled",
        "label": {"name": "run-ci"},
        "number": int(number),
        "pull_request": pull,
        "repository": pull["base"]["repo"],
    }
    return act("pull_request", event, {"pr-ci": without_github(workflow), **cut}, work, sys.argv[3:])


if __name__ == "__main__":
    sys.exit(main())
