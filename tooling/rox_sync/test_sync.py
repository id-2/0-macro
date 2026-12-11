import hashlib
import json
import os
import subprocess
import sys
import tempfile
import unittest
import zlib
from pathlib import Path


SYNC = Path(__file__).with_name("sync.py").resolve()
FILE = b"100644"
EXECUTABLE = b"100755"
SYMLINK = b"120000"


class SyncFixture(unittest.TestCase):
    def setUp(self):
        temp = tempfile.TemporaryDirectory()
        self.addCleanup(temp.cleanup)
        self.root = Path(temp.name)
        self.repo = self.root / 'original:git "source"'
        self.repo.mkdir()
        self.env = {key: value for key, value in os.environ.items() if not key.upper().startswith("GIT_")}
        self.env.update({
            "PATH": "/opt/homebrew/bin:/usr/local/bin:/usr/bin:/bin",
            "GIT_CONFIG_NOSYSTEM": "1",
            "GIT_CONFIG_GLOBAL": os.devnull,
            "GIT_AUTHOR_NAME": "Fixture",
            "GIT_AUTHOR_EMAIL": "fixture@example.invalid",
            "GIT_AUTHOR_DATE": "2000-01-01T00:00:00+00:00",
            "GIT_COMMITTER_NAME": "Fixture",
            "GIT_COMMITTER_EMAIL": "fixture@example.invalid",
            "GIT_COMMITTER_DATE": "2000-01-01T00:00:00+00:00",
        })
        self.git("init", "--quiet", "--template=", "--object-format=sha1", "--initial-branch=original")

    def git(self, *args, data=None):
        result = subprocess.run(
            ("git", "-C", str(self.repo), *args), input=data,
            capture_output=True, env=self.env, check=True,
        )
        return result.stdout.rstrip(b"\n")

    def blob(self, content):
        return self.git("hash-object", "-w", "--stdin", data=content)

    def tree(self, files):
        children = {}
        entries = []
        for path, (mode, oid) in files.items():
            name, separator, rest = path.partition(b"/")
            if separator:
                children.setdefault(name, {})[rest] = (mode, oid)
            else:
                kind = b"commit" if mode == b"160000" else b"blob"
                entries.append(mode + b" " + kind + b" " + oid + b"\t" + name + b"\0")
        for name, descendants in children.items():
            oid = self.tree(descendants)
            entries.append(b"040000 tree " + oid + b"\t" + name + b"\0")
        return self.git("mktree", "-z", data=b"".join(entries))

    def commit(self, files, parent=None, *, tree=None, message=b"real fixture commit\n"):
        tree = self.tree(files) if tree is None else tree
        args = ["commit-tree", tree.decode("ascii")]
        if parent:
            args.extend(("-p", parent))
        return self.git(*args, data=message).decode("ascii")

    def invoke(self, command, *args):
        return subprocess.run(
            (sys.executable, str(SYNC), command, "--repo", str(self.repo), *map(str, args)),
            capture_output=True, env=self.env, text=True, check=False,
        )

    def plan(self, base, rox, upstream, output, *, jobs=1):
        return self.invoke(
            "plan", "--base", base, "--rox", rox, "--upstream", upstream,
            "--output", output, "--jobs", jobs,
        )

    def local_state(self):
        return {
            path.relative_to(self.repo): path.read_bytes()
            for path in self.repo.rglob("*") if path.is_file()
        }

    def test_parallel_byte_exact_replay_leaves_dirty_worktree_index_and_refs_untouched(self):
        original_brand = self.blob(b"Macro\n")
        rox_brand = self.blob("Рокс\n".encode())
        original_binary = self.blob(b"\x00\x80\xfe\n")
        rox_binary = self.blob(b"\x00\xfe\xfe\r\n")
        script = self.blob(b"#!/bin/sh\nexit 0\n")
        schema = self.blob(b"CREATE TABLE fixture_table();\n")
        published = self.blob(b"public\n")
        link = self.blob(b"../logo\n")
        raw_name = b"apps/web/literal\ttab\n\xff"
        base_files = {
            b"apps/web/branding.txt": (FILE, original_brand),
            b"apps/web/logo": (FILE, original_binary),
            b"apps/web/obsolete": (FILE, original_brand),
            b"apps/web/OLD": (FILE, original_brand),
            b"tooling/bootstrap.sh": (FILE, script),
        }
        rox_files = base_files | {
            b"apps/web/branding.txt": (FILE, rox_brand),
            b"apps/web/logo": (FILE, rox_binary),
            b"apps/web/old": (FILE, original_brand),
            raw_name: (FILE, rox_binary),
            b"apps/web/image": (SYMLINK, link),
            b"docs/public.txt": (FILE, published),
            b"tooling/bootstrap.sh": (EXECUTABLE, script),
        }
        del rox_files[b"apps/web/obsolete"]
        del rox_files[b"apps/web/OLD"]
        upstream_files = base_files | {
            b"crates/rox_db_client/migrations/20260101_fixture.sql": (FILE, schema),
            b"docs/public.txt": (FILE, published),
        }
        base = self.commit(base_files)
        rox = self.commit(rox_files, base, message=b"brand, binary, rename and mode updates\n")
        upstream = self.commit(upstream_files, base, message=b"migration and public docs\n")
        rox_tree = self.git("rev-parse", f"{rox}^{{tree}}")
        self.git("update-ref", "refs/heads/original", rox)
        self.git("update-ref", "refs/heads/archive", base)
        self.git("update-index", "--add", "--cacheinfo", f"100644,{script.decode('ascii')},staged.txt")
        (self.repo / "staged.txt").write_bytes(b"also dirty\n")
        (self.repo / "untracked.txt").write_bytes(b"kept in caller worktree\n")
        before = self.local_state()

        serial_plan = self.root / "serial.json"
        parallel_plan = self.root / "parallel.json"
        for plan, workers in ((serial_plan, 1), (parallel_plan, 4)):
            result = self.plan(base, rox, upstream, plan, jobs=workers)
            self.assertEqual(result.returncode, 0, result.stderr)
        self.assertEqual(serial_plan.read_bytes(), parallel_plan.read_bytes())
        manifest = json.loads(serial_plan.read_bytes())
        decisions = {row["path"]: row for row in manifest["paths"]}
        self.assertEqual(decisions["apps/web/branding.txt"]["source"], "rox")
        self.assertEqual(decisions["apps/web/obsolete"]["source"], "rox")
        self.assertIsNone(decisions["apps/web/obsolete"]["result"])
        self.assertEqual(decisions["docs/public.txt"]["source"], "equal")
        migration = decisions["crates/rox_db_client/migrations/20260101_fixture.sql"]
        self.assertEqual((migration["source"], migration["owner"]), ("upstream", "crates/rox_db_client"))
        self.assertEqual(decisions[raw_name.decode("utf-8", "surrogateescape")]["result"]["oid"], rox_binary.decode())
        self.assertEqual(manifest["blockers"], [])

        receipts = [self.root / "serial-receipt.json", self.root / "parallel-receipt.json"]
        for plan, receipt, workers in zip((serial_plan, parallel_plan), receipts, (4, 1)):
            result = self.invoke("replay", "--plan", plan, "--output", receipt, "--jobs", workers)
            self.assertEqual(result.returncode, 0, result.stderr)
        self.assertEqual(receipts[0].read_bytes(), receipts[1].read_bytes())
        receipt = json.loads(receipts[0].read_bytes())
        self.assertEqual(receipt["plan_sha256"], hashlib.sha256(serial_plan.read_bytes()).hexdigest())
        self.assertEqual(receipt["pins"], {"base": base, "rox": rox, "upstream": upstream})

        ancestor_plan = self.root / "ancestor.json"
        ancestor_receipt = self.root / "ancestor-receipt.json"
        result = self.plan(base, rox, base, ancestor_plan)
        self.assertEqual(result.returncode, 0, result.stderr)
        result = self.invoke("replay", "--plan", ancestor_plan, "--output", ancestor_receipt)
        self.assertEqual(result.returncode, 0, result.stderr)
        self.assertEqual(json.loads(ancestor_receipt.read_bytes())["tree"], rox_tree.decode("ascii"))
        self.assertEqual(self.local_state(), before)
        expected_tree = self.tree(rox_files | {
            b"crates/rox_db_client/migrations/20260101_fixture.sql": (FILE, schema),
        })
        self.assertEqual(receipt["tree"], expected_tree.decode("ascii"))

    def test_conflict_reports_all_paths_and_refuses_to_replay(self):
        base_blob, rox_blob, upstream_blob = map(self.blob, (b"original", b"ROX", b"upstream"))
        path = b"apps/web/name"
        base = self.commit({path: (FILE, base_blob)})
        rox = self.commit({path: (FILE, rox_blob), b"docker/compose.yml": (FILE, rox_blob)}, base)
        upstream = self.commit({path: (FILE, upstream_blob)}, base)
        plan = self.root / "conflict.json"
        result = self.plan(base, rox, upstream, plan, jobs=3)
        self.assertEqual(result.returncode, 2, result.stderr)
        manifest = json.loads(plan.read_bytes())
        self.assertEqual([row["path"] for row in manifest["paths"]], ["apps/web/name", "docker/compose.yml"])
        self.assertEqual(manifest["blockers"], [{
            "reason": "path-conflict", "input": "result", "paths": ["apps/web/name"],
            "owners": ["apps/web"],
        }])
        self.assertIsNone(manifest["paths"][0]["source"])
        self.assertEqual(manifest["paths"][1]["source"], "rox")
        receipt = self.root / "must-not-exist.json"
        result = self.invoke("replay", "--plan", plan, "--output", receipt)
        self.assertEqual(result.returncode, 2, result.stderr)
        self.assertFalse(receipt.exists())

    def test_combined_file_directory_and_case_collisions_are_blocked(self):
        blob = self.blob(b"data")
        base = self.commit({})
        rox = self.commit({b"root": (FILE, blob), b"Settings/local": (FILE, blob)}, base)
        upstream = self.commit({b"root/remote": (FILE, blob), b"settings/remote": (FILE, blob)}, base)
        plan = self.root / "collisions.json"
        result = self.plan(base, rox, upstream, plan)
        self.assertEqual(result.returncode, 2, result.stderr)
        blockers = json.loads(plan.read_bytes())["blockers"]
        self.assertEqual({(row["reason"], row["input"], tuple(row["paths"])) for row in blockers}, {
            ("file-directory-collision", "result", ("root", "root/remote")),
            ("case-collision", "result", ("Settings/local", "settings/remote")),
        })

    def test_unsupported_gitlink_and_raw_noncanonical_mode_are_reported(self):
        base = self.commit({})
        rox = self.commit({b"gitlink": (b"160000", base.encode("ascii"))}, base)
        oid = self.blob(b"contents")
        raw = self.git(
            "hash-object", "-w", "-t", "tree", "--literally", "--stdin",
            data=b"100664 legacy\0" + bytes.fromhex(oid.decode("ascii")),
        )
        upstream = self.commit(None, base, tree=raw)
        plan = self.root / "unsupported.json"
        result = self.plan(base, rox, upstream, plan)
        self.assertEqual(result.returncode, 2, result.stderr)
        issues = json.loads(plan.read_bytes())["blockers"]
        self.assertEqual({(row["input"], row["mode"], tuple(row["paths"])) for row in issues}, {
            ("rox", "160000", ("gitlink",)), ("upstream", "100664", ("legacy",)),
        })

    def test_corrupted_manifest_cannot_remove_a_conflict(self):
        base = self.commit({})
        rox = self.commit({b"same": (FILE, self.blob(b"ROX"))}, base)
        upstream = self.commit({b"same": (FILE, self.blob(b"upstream"))}, base)
        plan = self.root / "plan.json"
        result = self.plan(base, rox, upstream, plan)
        self.assertEqual(result.returncode, 2, result.stderr)
        manifest = json.loads(plan.read_bytes())
        manifest["blockers"] = []
        manifest["paths"][0]["source"] = "rox"
        manifest["paths"][0]["result"] = manifest["paths"][0]["rox"]
        plan.write_text(json.dumps(manifest, sort_keys=True, indent=2) + "\n")
        receipt = self.root / "must-not-exist.json"
        result = self.invoke("replay", "--plan", plan, "--output", receipt)
        self.assertEqual(result.returncode, 1, result.stderr)
        self.assertIn("does not match", result.stderr)
        self.assertFalse(receipt.exists())

    def test_absent_commit_abbreviation_and_blob_pin_leave_no_manifest(self):
        base = self.commit({})
        absent = "f" * 40
        # Even a ref that looks like a commit ID cannot satisfy an absent object pin.
        self.git("update-ref", f"refs/heads/{absent}", base)
        blob = self.blob(b"not a commit").decode("ascii")
        for upstream in (absent, base[:12], blob):
            with self.subTest(upstream=upstream):
                output = self.root / "must-not-exist.json"
                result = self.plan(base, base, upstream, output)
                self.assertEqual(result.returncode, 1, result.stderr)
                self.assertFalse(output.exists())

    def test_metadata_only_plan_succeeds_but_replay_rejects_missing_selected_blob(self):
        available = self.commit({})
        missing = b"7" * 40
        tree = self.git("mktree", "-z", "--missing", data=b"100644 blob " + missing + b"\tremote.txt\0")
        partial = self.commit(None, available, tree=tree)
        plan = self.root / "partial.json"
        result = self.plan(available, available, partial, plan)
        self.assertEqual(result.returncode, 0, result.stderr)
        manifest = json.loads(plan.read_bytes())
        self.assertEqual(manifest["scope"], "planning-only")
        self.assertEqual(manifest["paths"][0]["result"]["oid"], missing.decode("ascii"))
        receipt = self.root / "missing-blob-receipt.json"
        result = self.invoke("replay", "--plan", plan, "--output", receipt)
        self.assertEqual(result.returncode, 1, result.stderr)
        self.assertIn("is not an available blob object", result.stderr)
        self.assertFalse(receipt.exists())

        removal = self.commit({}, partial)
        plan = self.root / "deletion.json"
        result = self.plan(partial, removal, partial, plan)
        self.assertEqual(result.returncode, 0, result.stderr)
        result = self.invoke("replay", "--plan", plan, "--output", receipt)
        self.assertEqual(result.returncode, 0, result.stderr)
        self.assertEqual(json.loads(receipt.read_bytes())["tree"], self.tree({}).decode("ascii"))

    def test_replay_rejects_present_blob_with_corrupt_contents(self):
        oid = self.blob(b"original")
        pin = self.commit({b"logo": (FILE, oid)})
        loose = self.repo / ".git" / "objects" / oid[:2].decode("ascii") / oid[2:].decode("ascii")
        loose.chmod(0o600)
        loose.write_bytes(zlib.compress(b"blob 8\0corrupt!"))
        plan = self.root / "plan.json"
        result = self.plan(pin, pin, pin, plan)
        self.assertEqual(result.returncode, 0, result.stderr)
        receipt = self.root / "corrupt-blob-receipt.json"
        result = self.invoke("replay", "--plan", plan, "--output", receipt)
        self.assertEqual(result.returncode, 1, result.stderr)
        self.assertIn("contents do not match object ID", result.stderr)
        self.assertFalse(receipt.exists())

    def test_existing_outputs_and_repository_outputs_are_refused(self):
        commit = self.commit({})
        plan = self.root / "plan.json"
        existing = self.root / "existing.json"
        existing.write_bytes(b"leave this alone")
        result = self.plan(commit, commit, commit, existing)
        self.assertEqual(result.returncode, 1, result.stderr)
        result = self.plan(commit, commit, commit, plan)
        self.assertEqual(result.returncode, 0, result.stderr)
        result = self.invoke("replay", "--plan", plan, "--output", existing)
        self.assertEqual(result.returncode, 1, result.stderr)
        self.assertEqual(existing.read_bytes(), b"leave this alone")
        for protected in (self.repo / "new.json", self.repo / ".git" / "refs" / "new.json"):
            result = self.plan(commit, commit, commit, protected)
            self.assertEqual(result.returncode, 1, result.stderr)
            self.assertFalse(protected.exists())


if __name__ == "__main__":
    unittest.main()
