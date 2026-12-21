---
pr: 164
title: "fix(storage): sign self-hosted file links and forward upload events"
date: 2026-12-21
area: "storage"
crates:
  - "rox_aws_config"
  - "document_storage_service"
paths:
  - "crates/aws/rox_aws_config/AGENTS.md"
  - "crates/aws/rox_aws_config/src/lib.rs"
  - "crates/aws/rox_aws_config/src/test.rs"
  - "crates/documents/documents/outbound/src/signing_mode.rs"
  - "docs/guides/production-rox-one.md"
  - "infra/self-hosted/AGENTS.md"
  - "infra/self-hosted/CLAUDE.md"
  - "infra/self-hosted/notification.toml"
  - "infra/self-hosted/storage-routes.caddy"
  - "infra/self-hosted/storage_events.py"
  - "infra/self-hosted/storage_gate.py"
  - "infra/self-hosted/test_storage_events.py"
  - "infra/self-hosted/test_storage_gate.py"
  - "services/document_storage_service/src/config.rs"
  - "services/document_storage_service/src/server.rs"
  - "services/document_storage_service/src/service/cloudfront.rs"
  - "tooling/just/check.just"
severity: user-facing
source: written
---

# fix(storage): sign self-hosted file links and forward upload events

[#164](https://github.com/id-2/0-macro/pull/164).

## Symptom

On a self-hosted stack, files could not be uploaded or opened, an upload that
did arrive stayed in "processing", and call recordings were lost. The storage
also accepted a key published in this repository.

## Root cause

The self-hosted stack reused the local development setup, which assumes nobody
outside can reach it:

- The S3 client always signed with the SDK's test credentials.
- Document links were left unsigned whenever AWS was local, so the only way to
  serve them was anonymous access to the storage.
- Uploads are finished by S3 "object created" messages. They were configured on
  LocalStack, while the files go to SeaweedFS, which never sends them.
- The call recorder was given an address with a path prefix. It signs the whole
  path, and also `Accept-Encoding`, which Cloudflare rewrites.

## Fix

- The storage key pair comes from the environment. Setting it also turns on link
  signing.
- `storage_gate.py` checks a signed link and redirects to a short-lived S3 one.
- `storage_events.py` turns the storage's webhook into the messages the services
  expect.
- `CALL_RECORDING_S3_ENDPOINT` names the recorder's address without a prefix.

## How it was found

Uploading a file and recording a call on a running self-hosted stack.

## Prevention

Unit tests cover the key pair, the link check and the upload message. Nothing in
CI runs a whole self-hosted stack, so the production guide now lists the upload
and recording checks to do after a change.

## Prior art

None found.
