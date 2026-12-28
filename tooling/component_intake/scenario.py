"""Exercise a temporary local contributor checkout and a complete settlement window."""

from copy import deepcopy
import json
import os
import subprocess
import sys
from pathlib import Path
from tempfile import TemporaryDirectory

from intake import canonical, digest, git, preview, proposal


def rejected(operation):
    try:
        operation()
    except ValueError:
        return
    raise AssertionError("expected intake rejection")


def verify():
    with TemporaryDirectory() as location:
        repo = Path(location)
        url = "https://github.com/example/example"
        git(repo, "init", "-q", "-b", "main")
        git(repo, "config", "user.name", "Example")
        git(repo, "config", "user.email", "user@example.com")
        git(repo, "remote", "add", "origin", url + ".git")
        (repo / "LICENSE").write_text("Synthetic license fixture", encoding="utf-8")
        sample = Path(__file__).resolve().parents[2] / "extensions/rox.factory/rox-extension.json"
        manifest = json.loads(sample.read_bytes())
        for entry in manifest["contributions"]:
            if entry["kind"] == "agentTool" and entry["id"] in ("board", "assign"):
                entry["outputSchema"] = {"type": "object"}
        (repo / "rox-extension.json").write_text(json.dumps(manifest), encoding="utf-8")
        os.symlink("LICENSE", repo / "alias")
        git(repo, "add", "LICENSE", "alias", "rox-extension.json")
        git(repo, "commit", "-qm", "add fixture")
        pin = git(repo, "rev-parse", "HEAD").decode().strip()
        names = ("rox-extension.json", "LICENSE", "MIT")
        report = proposal(repo, url, pin, *names)
        assert "missing-output" in report["review"] and "external-effects" in report["review"]
        assert report["status"] == "proposed"
        (repo / "rox-extension.json").write_text("invalid local edit", encoding="utf-8")
        assert proposal(repo, url, pin, *names) == report
        rejected(lambda: proposal(repo, url, "HEAD", *names))
        rejected(lambda: proposal(repo, url, "0" * 40, *names))
        rejected(lambda: proposal(repo, url + "-other", pin, *names))
        rejected(lambda: proposal(repo, url, pin, names[0], "../LICENSE", "MIT"))
        rejected(lambda: proposal(repo, url, pin, names[0], "alias", "MIT"))
        rejected(lambda: proposal(repo, url, pin, names[0], "LICENSE", "ISC"))

        agreement = {
            "id": "a1", "proposalId": report["proposalId"], "approvedBy": "operator",
            "approvalRef": "review-1", "poolBps": 1000, "shares": [
                {"operation": "board", "recipient": "first", "weightBps": 5000},
                {"operation": "assign", "recipient": "second", "weightBps": 5000},
            ],
        }
        paid = dict(id="r1", agreement="a1", kind="settled", against=None, cents=4900)
        refund = dict(id="r2", agreement="a1", kind="refund", against="r1", cents=390)
        window = {"agreement": agreement, "lines": [refund, paid, paid, refund]}
        def evaluate(data):
            return preview(report, data, digest(canonical(data["agreement"])))

        rejected(lambda: preview(report, window, "wrong-approval"))
        result = evaluate(window)
        assert result["uniqueLines"] == 2
        assert result["recipientCents"] == {"first": 225, "second": 226}
        assert result["remainingCents"] + result["poolCents"] == result["netCents"] == 4510
        reversed_sale = dict(window, lines=[paid, dict(refund, cents=4900)])
        assert evaluate(reversed_sale)["poolCents"] == 0
        rejected(lambda: evaluate(dict(window, lines=[paid, dict(paid, cents=5000)])))
        rejected(lambda: evaluate(dict(window, lines=[refund])))
        rejected(lambda: evaluate(dict(window, lines=[paid, dict(refund, cents=4901)])))
        rejected(lambda: evaluate(dict(window, lines=[paid, refund, dict(refund, id="r3", cents=4700)])))
        rejected(lambda: evaluate(dict(window, agreement=dict(agreement, proposalId="old"))))
        rejected(lambda: evaluate(dict(window, agreement=dict(agreement, poolBps=10001))))
        bad = deepcopy(window)
        bad["agreement"]["shares"][0]["operation"] = "assign"
        rejected(lambda: evaluate(bad))
        bad["agreement"]["shares"][0]["operation"] = "verdict"
        rejected(lambda: evaluate(bad))
        receipt = repo / "snapshot.json"
        receipt.write_bytes(canonical(window))
        invocation = [
            sys.executable, "-B", str(Path(__file__).with_name("intake.py")), str(repo),
            "--repo", url, "--commit", pin, "--manifest", names[0], "--license-file", names[1],
            "--license", names[2], "--preview", str(receipt),
            "--approval-sha256", digest(canonical(agreement)),
        ]
        ran = subprocess.run(invocation, capture_output=True, check=True, timeout=20)
        assert json.loads(ran.stdout) == dict(report, royaltyPreview=result)
        print(json.dumps(result, sort_keys=True))


if __name__ == "__main__":
    verify()
