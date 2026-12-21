# infra/self-hosted

## What it is

Pieces a single-server Rox stack needs in place of managed cloud services.

## Scope

- Owns: `storage_gate.py`, which checks CloudFront-style signed file links and
  redirects a valid one to a short-lived S3 link.
- Not here: link signing → `services/document_storage_service`,
  `crates/documents/documents/outbound`; the storage key pair →
  `crates/aws/rox_aws_config`.

## Checks

- `\cd infra/self-hosted && python3 -m unittest test_storage_gate`

## Gotchas

- Standard library only: the gate runs in a bare Python image.
- The signed resource is the public URL, so `PUBLIC_URL` must match the
  distribution URL the services sign, including the path prefix.
- The proxy must pass the untouched request URI in `X-Original-Uri`; a decoded
  or rewritten one fails the signature check.
- `S3_HOST` is the host the storage sees after the proxy, not the public one.
- Never log a request: a signed link is a credential.

## Related

- Docs: `docs/guides/production-rox-one.md`, section 9
