"""Run one suite of `Main Tests` outside GitHub Actions.

`act` runs the suite's generated workflow, as `pr_ci.py` does for `PR CI`. It
always runs every test: `Main Tests`' first job, which finds the last pass, and
its last, which alerts, both need GitHub. The exit code is the result. Run from
the checked-out commit to test.
"""

import shlex
import sys
from pathlib import Path

import yaml

from pr_ci import PLATFORMS, Loader, act

SUITES = {"rust": "cloud_storage_tests.yml", "web": "web-app-tests.yml"}
# The build machine has 32 cores but 32 GB of memory, half of what this many
# compilers and linkers were given on Namespace.
RUST_JOBS = "16"


def start_services(services: dict[str, dict]) -> str:
    """A script that starts a job's service containers and waits for them.

    `act` gives a job with `services` a network of its own, where the tests'
    `localhost` is not the services'. Without them the job shares the machine's
    network, and so reaches the ports published here.
    """
    lines = ["set -euo pipefail"]
    for name, service in services.items():
        command = ["docker", "run", "--detach", "--name", f"service-{name}"]
        for key, value in service.get("env", {}).items():
            command += ["--env", f"{key}={value}"]
        for port in service.get("ports", []):
            command += ["--publish", str(port)]
        options = shlex.split(service.get("options", ""))
        # The memory that a database in /dev/shm takes is needed by the build.
        while "-v" in options:
            at = options.index("-v")
            del options[at : at + 2]
        lines.append(shlex.join([*command, *options, service["image"]]))

    for name in services:
        health = shlex.join(
            ["docker", "inspect", "--format", "{{.State.Health.Status}}", f"service-{name}"]
        )
        lines += [
            "for _ in $(seq 1 60); do",
            f'  [ "$({health})" = healthy ] && break',
            "  sleep 1",
            "done",
            f'[ "$({health})" = healthy ] || {{ docker logs service-{name}; exit 1; }}',
        ]
    return "\n".join(lines)


def without_github(suite: dict) -> dict:
    """The suite as a workflow of its own, started by hand."""
    suite["on"] = {"workflow_dispatch": {"inputs": suite["on"]["workflow_call"]["inputs"]}}
    for job_id, job in suite["jobs"].items():
        # `act` skips a job on a label it has no image for, and still succeeds.
        if job["runs-on"] not in PLATFORMS:
            sys.exit(f"{job_id} runs on {job['runs-on']!r}, which this build has no image for.")

        # Nothing outlives the build; the log names the tests that failed.
        job["steps"] = [
            step
            for step in job["steps"]
            if not step.get("uses", "").startswith("actions/upload-artifact@")
        ]
        services = job.pop("services", None)
        if services:
            start = {"name": "Start services", "shell": "bash", "run": start_services(services)}
            job["steps"].insert(0, start)
        if "NEXTEST_TEST_THREADS" in job.get("env", {}):
            job["env"] |= {"NEXTEST_TEST_THREADS": RUST_JOBS, "CARGO_BUILD_JOBS": RUST_JOBS}
    return suite


def main() -> int:
    name, work = sys.argv[1], Path(sys.argv[2])
    if name not in SUITES:
        sys.exit(f"Unknown suite {name!r}: use one of {', '.join(SUITES)}.")

    path = Path(".github/workflows") / SUITES[name]
    suite = without_github(yaml.load(path.read_text(), Loader))
    # No base commit: every test runs.
    event = {"inputs": {"base": "", "main_caches": "false"}, "ref": "refs/heads/main"}
    return act("workflow_dispatch", event, {name: suite}, work, sys.argv[3:])


if __name__ == "__main__":
    sys.exit(main())
