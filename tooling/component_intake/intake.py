"""Inspect a pinned local checkout. No handler, package or network is loaded."""

import argparse
import hashlib
import json
import os
from pathlib import Path
import re
import subprocess
import sys


def require(ok, message):
    if not ok:
        raise ValueError(message)


def fields(value, names):
    require(isinstance(value, dict) and set(value) == set(names.split()),
            f"expected fields {names}")


def identifier(value):
    require(isinstance(value, str) and re.fullmatch(r"[A-Za-z0-9][A-Za-z0-9_.-]{0,119}", value),
            "invalid identifier")
    return value


def unique(pairs):
    obj = {}
    for key, value in pairs:
        require(key not in obj, "duplicate JSON field")
        obj[key] = value
    return obj


def digest(raw):
    return hashlib.sha256(raw).hexdigest()


def canonical(value):
    return json.dumps(value, allow_nan=False, sort_keys=True, separators=(",", ":")).encode()


def git(repo, *args):
    command = [
        "git", "--no-pager", "--no-replace-objects", "--no-lazy-fetch", "--literal-pathspecs",
        "-c", "protocol.allow=never", "-c", "core.hooksPath=/dev/null", "-c", "core.fsmonitor=false",
        "-C", str(repo), *args,
    ]
    env = {"PATH": os.environ["PATH"], "GIT_CONFIG_NOSYSTEM": "1", "GIT_CONFIG_GLOBAL": os.devnull,
           "GIT_TERMINAL_PROMPT": "0", "LC_ALL": "C"}
    output = subprocess.run(command, env=env, stdin=subprocess.DEVNULL, capture_output=True, timeout=10)
    require(output.returncode == 0, "local git lookup failed")
    return output.stdout


def blob(repo, pin, name):
    for part in name.split("/"):
        require(part not in ("", ".", "..", ".git") and
                re.fullmatch(r"[a-zA-Z0-9_.-]+", part), "invalid repository path")
    entry = git(repo, "ls-tree", "-z", pin, "--", name)
    metadata, _, path = entry.partition(b"\t")
    require(path == name.encode() + b"\0", "expected one exact path")
    mode, kind, oid = metadata.split()
    require(mode in (b"100644", b"100755") and kind == b"blob", "expected regular file")
    size = int(git(repo, "cat-file", "-s", oid.decode()))
    require(0 < size <= 512 * 1024, "blob outside size limit")
    raw = git(repo, "cat-file", "blob", oid.decode())
    require(len(raw) == size, "unexpected blob size")
    return raw


def schema_summary(schema):
    require(isinstance(schema, dict), "expected schema object")
    props = schema.get("properties", {})
    require(isinstance(props, dict), "invalid schema properties")
    return {"sha256": digest(canonical(schema)), "properties": sorted(props)}


def proposal(repo, url, pin, manifest_path, license_path, license_id):
    require(re.fullmatch(r"https://github\.com/[\w-]+/[\w.-]+", url, re.ASCII)
            and url.rsplit("/", 1)[1] not in (".", "..") and not url.endswith(".git"),
            "expected https://github.com/owner/repository")
    require(re.fullmatch(r"[0-9a-f]{40}", pin), "full commit required")
    require((repo / ".git").is_dir() and not (repo / ".git").is_symlink(),
            "expected a standalone local checkout")
    origin = git(repo, "config", "--local", "--no-includes", "--get-all", "remote.origin.url")
    require(origin.decode().splitlines() in ([url], [url + ".git"]), "unexpected origin")
    require(git(repo, "rev-parse", "--verify", "HEAD^{commit}").decode().strip() == pin,
            "checkout does not match the reviewed commit")
    require(manifest_path != license_path, "license must be separate")
    manifest_bytes = blob(repo, pin, manifest_path)
    license_bytes = blob(repo, pin, license_path)
    require(license_bytes.decode("utf-8").strip(), "empty license")
    manifest = json.loads(manifest_bytes, object_pairs_hook=unique)
    require(isinstance(manifest, dict) and manifest.get("manifestVersion") == "0.2",
            "expected an extension manifest v0.2")
    require(manifest.get("license") == identifier(license_id), "license declaration mismatch")
    package = identifier(manifest.get("id"))
    version = identifier(manifest.get("version"))
    entries = manifest.get("contributions")
    permissions = manifest.get("permissions")
    require(isinstance(entries, list) and isinstance(permissions, list), "expected manifest lists")
    grants = set()
    for grant in permissions:
        require(isinstance(grant, dict), "invalid grant")
        grants.add(identifier(grant.get("capability")))

    tools = {}
    gates = {"verify-origin", "license-and-ownership", "publisher-identity",
             "schema-and-handler-tests", "permission-review", "catalog-approval"}
    for item in entries:
        require(isinstance(item, dict), "invalid contribution")
        if item.get("kind") != "agentTool":
            gates.add("other-contributions")
            continue
        op = identifier(item.get("id"))
        require(op not in tools, "duplicate operation")
        requires = item.get("requires")
        require(isinstance(requires, list), "missing capability declarations")
        required = {identifier(x) for x in requires}
        require(required <= grants, "undeclared capability")
        hint = item.get("hint")
        require(hint in ("readonly", "write", "destructive"), "unknown operation hint")
        if hint != "readonly" or item.get("openWorld"):
            gates.add("external-effects")
        output = item.get("outputSchema")
        if output is None:
            gates.add("missing-output")
        tools[op] = {
            "package": package, "version": version, "operation": op, "hint": hint,
            "requires": sorted(required), "input": schema_summary(item.get("inputSchema")),
            "output": schema_summary(output) if output is not None else None,
        }
    require(tools, "no agent tools")
    result = {
        "status": "proposed", "repository": url, "commit": pin, "permissions": sorted(grants),
        "manifest": {"path": manifest_path, "sha256": digest(manifest_bytes)},
        "license": {"path": license_path, "id": license_id, "sha256": digest(license_bytes)},
        "review": sorted(gates), "tools": [tools[key] for key in sorted(tools)],
    }
    return dict(result, proposalId=digest(canonical(result)))


def number(value, maximum):
    require(type(value) is int and 0 < value <= maximum, "expected bounded positive integer")
    return value


def preview(proposed, batch, approval_pin):
    fields(batch, "agreement lines")
    agreement = batch["agreement"]
    fields(agreement, "id proposalId approvedBy approvalRef poolBps shares")
    agreement_hash = digest(canonical(agreement))
    require(agreement_hash == approval_pin, "agreement does not match approval pin")
    agreement_id = identifier(agreement["id"])
    identifier(agreement["approvedBy"])
    identifier(agreement["approvalRef"])
    require(agreement["proposalId"] == proposed["proposalId"], "stale approval")
    pool_bps = number(agreement["poolBps"], 10_000)
    tools = {t["operation"]: t for t in proposed["tools"]}
    shares = agreement["shares"]
    require(isinstance(shares, list) and shares, "expected shares")
    recipients = {}
    for share in shares:
        fields(share, "operation recipient weightBps")
        operation = identifier(share["operation"])
        require(operation in tools and operation not in recipients, "unknown or duplicate operation")
        require(tools[operation]["output"] is not None, "missing output contract")
        recipients[operation] = (identifier(share["recipient"]), number(share["weightBps"], 10_000))
    require(sum(weight for _, weight in recipients.values()) == 10_000, "invalid share total")

    # Each input is one provider line, not a delivery ID. Refunds can arrive first.
    lines = {}
    require(isinstance(batch["lines"], list), "expected receipt lines")
    for line in batch["lines"]:
        fields(line, "id agreement kind cents against")
        key = identifier(line["id"])
        require(line["agreement"] == agreement_id, "agreement mismatch")
        require(line["kind"] in ("settled", "refund"), "unsupported receipt")
        number(line["cents"], 10**12)
        if line["kind"] == "settled":
            require(line["against"] is None, "settlement cannot reverse another line")
        else:
            identifier(line["against"])
        require(key not in lines or line == lines[key], "conflicting receipt")
        lines[key] = line
    net = {key: line["cents"] for key, line in lines.items() if line["kind"] == "settled"}
    for line in lines.values():
        if line["kind"] == "refund":
            original = line["against"]
            require(original in net and line["cents"] <= net[original], "unmatched or excess refund")
            net[original] -= line["cents"]

    total = sum(net.values())
    pool = total * pool_bps // 10_000
    due = {}
    remainders = []
    for operation, (recipient, weight) in recipients.items():
        amount, remainder = divmod(pool * weight, 10_000)
        due[recipient] = due.get(recipient, 0) + amount
        remainders.append((-remainder, operation, recipient))
    for _, _, recipient in sorted(remainders)[:pool - sum(due.values())]:
        due[recipient] += 1
    return {"previewOnly": True, "agreement": agreement_id, "agreementSha256": agreement_hash,
            "uniqueLines": len(lines), "netCents": total, "poolCents": pool,
            "remainingCents": total - pool, "recipientCents": due}


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("checkout", type=Path)
    parser.add_argument("--repo", required=True)
    parser.add_argument("--commit", required=True)
    parser.add_argument("--manifest", required=True)
    parser.add_argument("--license-file", required=True)
    parser.add_argument("--license", required=True)
    parser.add_argument("--preview", type=Path)
    parser.add_argument("--approval-sha256", help="out-of-band digest of the approved agreement")
    args = parser.parse_args()
    report = proposal(args.checkout, args.repo, args.commit, args.manifest, args.license_file, args.license)
    if args.preview:
        batch = json.loads(args.preview.read_bytes(), object_pairs_hook=unique)
        report["royaltyPreview"] = preview(report, batch, args.approval_sha256)
    else:
        require(args.approval_sha256 is None, "approval pin requires --preview")
    print(json.dumps(report, indent=2, sort_keys=True))


if __name__ == "__main__":
    try:
        main()
    except (ValueError, OSError, RecursionError, subprocess.TimeoutExpired) as error:
        sys.exit(f"intake: {error}")
