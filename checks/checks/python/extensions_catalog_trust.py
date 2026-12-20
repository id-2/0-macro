"""The committed extensions catalog has an active production trust root, non-expiring signed documents, and Docker packaging.

`document_storage_service` refuses `test`-domain catalog signatures outside
`Environment::Local` and serves an empty catalog when `extensions/trust/roots.json`
is missing, when `index.json` or `revocations.json` is expired, or when the
container image omits `/app/extensions`. This check keeps `roots.json`, the
signed `production` index and revocation list (with at least 7 days of remaining
validity), and all service Dockerfiles packaging `document_storage_service` in
sync before a pull request merges.
"""

import base64
import binascii
import hashlib
import json
import re
import sys
from datetime import datetime, timedelta, timezone
from pathlib import Path

ROOTS_PATH = Path("extensions/trust/roots.json")
TRUST_DIR = Path("extensions/trust")
INDEX_PATH = Path("extensions/index/index.json")
INDEX_SIG_PATH = Path("extensions/index/index.json.sig")
REVOCATIONS_PATH = Path("extensions/index/revocations.json")
REVOCATIONS_SIG_PATH = Path("extensions/index/revocations.json.sig")

SERVICE_DOCKERFILES = (
    Path("docker/Dockerfile"),
    Path("docker/Dockerfile.prebuilt"),
    Path("docker/Dockerfile.rox-node"),
    Path("docker/Dockerfile.dev"),
)

CATALOG_ID = "rox"
MIN_REMAINING_DAYS = 7
FORBIDDEN_SECRET_KEYS = frozenset({"secretKey", "privateKey", "seed", "secret_key", "private_key"})
COPY_EXTENSIONS_RE = re.compile(
    r"^\s*COPY\b[^\n]*\bextensions/?\s+(?:/app/extensions|\./extensions)\s*$",
    re.MULTILINE,
)

RENEW_FIX = (
    "renew with `cargo run -p extension_catalog --features cli --bin extension-catalog -- "
    "renew --signing-key-file <outside-repo-key>` (see docs/runbooks/extensions-catalog-signing.md)"
)


def parse_rfc3339(raw: object, path: Path, field: str, errors: list[str]) -> datetime | None:
    if not isinstance(raw, str) or not raw.strip():
        errors.append(f"{path}: `{field}` must be a non-empty RFC 3339 string")
        return None
    normalized = raw[:-1] + "+00:00" if raw.endswith("Z") else raw
    try:
        parsed = datetime.fromisoformat(normalized)
    except ValueError as err:
        errors.append(f"{path}: `{field}` is not valid RFC 3339 ({err})")
        return None
    if parsed.tzinfo is None:
        errors.append(f"{path}: `{field}` must include a UTC offset")
        return None
    return parsed.astimezone(timezone.utc)


def contains_secret_field(node: object) -> str | None:
    if isinstance(node, dict):
        for key, value in node.items():
            if key in FORBIDDEN_SECRET_KEYS:
                return key
            nested = contains_secret_field(value)
            if nested is not None:
                return nested
    elif isinstance(node, list):
        for item in node:
            nested = contains_secret_field(item)
            if nested is not None:
                return nested
    return None


def load_json_object(path: Path, errors: list[str]) -> tuple[dict[str, object], bytes] | None:
    if not path.is_file():
        errors.append(f"{path}: file is missing")
        return None
    try:
        raw_bytes = path.read_bytes()
        data = json.loads(raw_bytes.decode("utf-8"))
    except (OSError, UnicodeDecodeError, ValueError) as err:
        errors.append(f"{path}: unreadable JSON ({err})")
        return None
    if not isinstance(data, dict):
        errors.append(f"{path}: top-level JSON value must be an object")
        return None
    return data, raw_bytes


def check_trust_roots(now: datetime, errors: list[str]) -> set[str]:
    if TRUST_DIR.is_dir():
        for trust_file in sorted(TRUST_DIR.glob("*.json")):
            loaded = load_json_object(trust_file, errors)
            if loaded is None:
                continue
            secret_field = contains_secret_field(loaded[0])
            if secret_field is not None:
                errors.append(
                    f"{trust_file}: contains private key field `{secret_field}`; private keys must never enter the repository"
                )

    loaded_roots = load_json_object(ROOTS_PATH, errors)
    if loaded_roots is None:
        return set()
    roots_doc, _ = loaded_roots

    if roots_doc.get("schemaVersion") != 1:
        errors.append(f"{ROOTS_PATH}: `schemaVersion` must be 1")

    keys = roots_doc.get("keys")
    if not isinstance(keys, list) or not keys:
        errors.append(f"{ROOTS_PATH}: `keys` must be a non-empty list")
        return set()

    active_prod_key_ids: set[str] = set()
    for idx, entry in enumerate(keys):
        if not isinstance(entry, dict):
            errors.append(f"{ROOTS_PATH}: keys[{idx}] must be an object")
            continue
        domain = entry.get("trustDomain")
        key_id = entry.get("keyId")
        if domain == "test":
            errors.append(f"{ROOTS_PATH}: holds test key `{key_id}`; test keys belong in test-trust-root.json only")
            continue
        if entry.get("algorithm") != "ed25519":
            errors.append(f"{ROOTS_PATH}: key `{key_id}` must use algorithm `ed25519`")
            continue
        pub_b64 = entry.get("publicKey")
        if not isinstance(pub_b64, str) or not isinstance(key_id, str):
            errors.append(f"{ROOTS_PATH}: keys[{idx}] must declare string `keyId` and `publicKey`")
            continue
        try:
            pub_raw = base64.b64decode(pub_b64, validate=True)
        except binascii.Error as err:
            errors.append(f"{ROOTS_PATH}: key `{key_id}` has invalid base64 `publicKey` ({err})")
            continue
        if len(pub_raw) != 32:
            errors.append(f"{ROOTS_PATH}: key `{key_id}` `publicKey` must decode to 32 bytes, got {len(pub_raw)}")
            continue
        expected_key_id = hashlib.sha256(pub_raw).hexdigest()[:16]
        if key_id != expected_key_id:
            errors.append(f"{ROOTS_PATH}: keyId `{key_id}` does not match publicKey digest `{expected_key_id}`")
            continue

        not_before = parse_rfc3339(entry.get("notBefore"), ROOTS_PATH, "notBefore", errors)
        not_after_raw = entry.get("notAfter")
        not_after = (
            parse_rfc3339(not_after_raw, ROOTS_PATH, "notAfter", errors)
            if not_after_raw is not None
            else None
        )
        if not_before is None:
            continue
        if not_after is not None and now >= not_after:
            continue
        if now < not_before:
            errors.append(f"{ROOTS_PATH}: key `{key_id}` `notBefore` ({not_before.isoformat()}) is in the future")
            continue

        if (
            domain == "production"
            and entry.get("catalogId") == CATALOG_ID
            and entry.get("status") == "active"
        ):
            active_prod_key_ids.add(key_id)

    if not active_prod_key_ids:
        errors.append(f"{ROOTS_PATH}: no active `production` Ed25519 trust root found for catalog `{CATALOG_ID}`")

    return active_prod_key_ids


def check_signed_document(
    doc_path: Path,
    sig_path: Path,
    expected_context: str,
    active_prod_key_ids: set[str],
    now: datetime,
    errors: list[str],
) -> None:
    loaded_doc = load_json_object(doc_path, errors)
    loaded_sig = load_json_object(sig_path, errors)
    if loaded_doc is None or loaded_sig is None:
        return
    doc, doc_bytes = loaded_doc
    sig, _ = loaded_sig

    if doc.get("schemaVersion") != 1:
        errors.append(f"{doc_path}: `schemaVersion` must be 1")
    if doc.get("catalogId") != CATALOG_ID:
        errors.append(f"{doc_path}: `catalogId` must be `{CATALOG_ID}`")
    if doc.get("trustDomain") != "production":
        errors.append(
            f"{doc_path}: `trustDomain` is `{doc.get('trustDomain')}`, expected `production`; {RENEW_FIX}"
        )

    generated_at = parse_rfc3339(doc.get("generatedAt"), doc_path, "generatedAt", errors)
    expires_at = parse_rfc3339(doc.get("expiresAt"), doc_path, "expiresAt", errors)
    if generated_at is not None and expires_at is not None:
        if expires_at <= generated_at:
            errors.append(f"{doc_path}: `expiresAt` must follow `generatedAt`")
        threshold = now + timedelta(days=MIN_REMAINING_DAYS)
        if expires_at <= threshold:
            errors.append(
                f"{doc_path}: expires at {expires_at.isoformat()}, within {MIN_REMAINING_DAYS} days of "
                f"{now.isoformat()}; {RENEW_FIX}"
            )

    if sig.get("schemaVersion") != 1:
        errors.append(f"{sig_path}: `schemaVersion` must be 1")
    if sig.get("context") != expected_context:
        errors.append(f"{sig_path}: `context` must be `{expected_context}`")
    if sig.get("catalogId") != CATALOG_ID:
        errors.append(f"{sig_path}: `catalogId` must be `{CATALOG_ID}`")
    if sig.get("trustDomain") != "production":
        errors.append(f"{sig_path}: `trustDomain` must be `production`")
    if sig.get("sequence") != doc.get("sequence"):
        errors.append(f"{sig_path}: `sequence` does not match {doc_path}")

    actual_sha256 = hashlib.sha256(doc_bytes).hexdigest()
    if sig.get("signedSha256") != actual_sha256:
        errors.append(f"{sig_path}: `signedSha256` does not match {doc_path} digest `{actual_sha256}`")

    signatures = sig.get("signatures")
    if not isinstance(signatures, list) or not signatures:
        errors.append(f"{sig_path}: `signatures` must be a non-empty list")
        return

    if active_prod_key_ids:
        matched = any(
            isinstance(item, dict)
            and item.get("algorithm") == "ed25519"
            and item.get("keyId") in active_prod_key_ids
            and isinstance(item.get("signature"), str)
            and len(item["signature"]) > 0
            for item in signatures
        )
        if not matched:
            errors.append(
                f"{sig_path}: no signature references an active production key in {ROOTS_PATH}"
            )


def check_dockerfiles(errors: list[str]) -> None:
    for dockerfile in SERVICE_DOCKERFILES:
        if not dockerfile.is_file():
            errors.append(f"{dockerfile}: service Dockerfile is missing")
            continue
        text = dockerfile.read_text(encoding="utf-8")
        if COPY_EXTENSIONS_RE.search(text) is None:
            errors.append(
                f"{dockerfile}: missing `COPY ... extensions /app/extensions` so non-local containers load signed extensions"
            )


def check(now: datetime | None = None) -> list[str]:
    effective_now = now if now is not None else datetime.now(timezone.utc)
    errors: list[str] = []
    active_prod_key_ids = check_trust_roots(effective_now, errors)
    check_signed_document(
        INDEX_PATH,
        INDEX_SIG_PATH,
        "rox-extension-index/v1",
        active_prod_key_ids,
        effective_now,
        errors,
    )
    check_signed_document(
        REVOCATIONS_PATH,
        REVOCATIONS_SIG_PATH,
        "rox-extension-revocations/v1",
        active_prod_key_ids,
        effective_now,
        errors,
    )
    check_dockerfiles(errors)
    return errors


def main(now: datetime | None = None) -> int:
    errors = check(now=now)
    for line in errors:
        print(line)
    return 1 if errors else 0


if __name__ == "__main__":
    sys.exit(main())
