"""extensions_catalog_trust fails on missing roots, expiring revocations, and missing Docker COPY."""

import base64
import contextlib
import hashlib
import io
import json
import shutil
import sys
import tempfile
import unittest
from datetime import datetime, timezone
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent.parent / "checks" / "python"))

import extensions_catalog_trust  # noqa: E402

FIXED_NOW = datetime(2026, 12, 20, 12, 0, 0, tzinfo=timezone.utc)
RAW_PUBLIC_KEY = bytes(range(32))
PUBLIC_KEY_B64 = base64.b64encode(RAW_PUBLIC_KEY).decode("ascii")
KEY_ID = hashlib.sha256(RAW_PUBLIC_KEY).hexdigest()[:16]


class ExtensionsCatalogTrustTest(unittest.TestCase):
    def setUp(self) -> None:
        self.root = Path(tempfile.mkdtemp())
        self.addCleanup(shutil.rmtree, self.root)
        (self.root / "extensions/trust").mkdir(parents=True)
        (self.root / "extensions/index").mkdir(parents=True)
        (self.root / "docker").mkdir(parents=True)

        self.write_json(
            "extensions/trust/roots.json",
            {
                "schemaVersion": 1,
                "keys": [
                    {
                        "algorithm": "ed25519",
                        "catalogId": "rox",
                        "keyId": KEY_ID,
                        "notBefore": "2026-12-15T00:00:00Z",
                        "publicKey": PUBLIC_KEY_B64,
                        "status": "active",
                        "trustDomain": "production",
                    }
                ],
            },
        )
        self.write_signed_doc(
            "extensions/index/index.json",
            "rox-extension-index/v1",
            {
                "catalogId": "rox",
                "expiresAt": "2027-06-20T00:00:00Z",
                "generatedAt": "2026-12-16T01:00:00Z",
                "packages": [],
                "previousSha256": None,
                "schemaVersion": 1,
                "sequence": 1,
                "trustDomain": "production",
            },
        )
        self.write_signed_doc(
            "extensions/index/revocations.json",
            "rox-extension-revocations/v1",
            {
                "catalogId": "rox",
                "entries": [],
                "expiresAt": "2027-03-20T00:00:00Z",
                "generatedAt": "2026-12-16T01:00:00Z",
                "schemaVersion": 1,
                "sequence": 1,
                "trustDomain": "production",
            },
        )
        for dockerfile in (
            "docker/Dockerfile",
            "docker/Dockerfile.prebuilt",
            "docker/Dockerfile.rox-node",
            "docker/Dockerfile.dev",
        ):
            (self.root / dockerfile).write_text(
                "FROM debian:trixie-slim\nWORKDIR /app\nCOPY --from=builder /app/extensions /app/extensions\n",
                encoding="utf-8",
            )

    def write_json(self, rel_path: str, payload: object) -> bytes:
        encoded = json.dumps(payload, indent=2, sort_keys=True).encode("utf-8")
        (self.root / rel_path).write_bytes(encoded)
        return encoded

    def write_signed_doc(self, rel_path: str, context: str, payload: dict[str, object]) -> None:
        raw = self.write_json(rel_path, payload)
        digest = hashlib.sha256(raw).hexdigest()
        self.write_json(
            f"{rel_path}.sig",
            {
                "catalogId": payload["catalogId"],
                "context": context,
                "schemaVersion": 1,
                "sequence": payload["sequence"],
                "signatures": [
                    {
                        "algorithm": "ed25519",
                        "keyId": KEY_ID,
                        "signature": base64.b64encode(b"s" * 64).decode("ascii"),
                    }
                ],
                "signedSha256": digest,
                "trustDomain": payload["trustDomain"],
            },
        )

    def run_check(self, now: datetime = FIXED_NOW) -> tuple[int, str]:
        out = io.StringIO()
        with contextlib.chdir(self.root), contextlib.redirect_stdout(out):
            code = extensions_catalog_trust.main(now=now)
        return code, out.getvalue()

    def test_valid_production_catalog_and_dockerfiles_pass(self) -> None:
        self.assertEqual(self.run_check(), (0, ""))

    def test_missing_roots_file_fails(self) -> None:
        (self.root / "extensions/trust/roots.json").unlink()
        code, out = self.run_check()
        self.assertEqual(code, 1)
        self.assertIn("extensions/trust/roots.json: file is missing", out)

    def test_private_key_field_in_trust_dir_fails(self) -> None:
        self.write_json(
            "extensions/trust/leaked.json",
            {"schemaVersion": 1, "secretKey": "never-commit"},
        )
        code, out = self.run_check()
        self.assertEqual(code, 1)
        self.assertIn("contains private key field `secretKey`", out)

    def test_revocations_expiring_within_seven_days_fails(self) -> None:
        self.write_signed_doc(
            "extensions/index/revocations.json",
            "rox-extension-revocations/v1",
            {
                "catalogId": "rox",
                "entries": [],
                "expiresAt": "2026-12-26T00:00:00Z",
                "generatedAt": "2026-12-16T01:00:00Z",
                "schemaVersion": 1,
                "sequence": 1,
                "trustDomain": "production",
            },
        )
        code, out = self.run_check()
        self.assertEqual(code, 1)
        self.assertIn("extensions/index/revocations.json: expires at", out)
        self.assertIn("within 7 days", out)

    def test_test_domain_revocations_fail(self) -> None:
        self.write_signed_doc(
            "extensions/index/revocations.json",
            "rox-extension-revocations/v1",
            {
                "catalogId": "rox",
                "entries": [],
                "expiresAt": "2027-03-20T00:00:00Z",
                "generatedAt": "2026-12-16T01:00:00Z",
                "schemaVersion": 1,
                "sequence": 1,
                "trustDomain": "test",
            },
        )
        code, out = self.run_check()
        self.assertEqual(code, 1)
        self.assertIn("expected `production`", out)

    def test_dockerfile_missing_extensions_copy_fails(self) -> None:
        (self.root / "docker/Dockerfile.rox-node").write_text(
            "FROM debian:trixie-slim\nWORKDIR /app\nCOPY --from=builder /out/ /app/out/\n",
            encoding="utf-8",
        )
        code, out = self.run_check()
        self.assertEqual(code, 1)
        self.assertIn("docker/Dockerfile.rox-node: missing `COPY ... extensions /app/extensions`", out)


if __name__ == "__main__":
    unittest.main()
