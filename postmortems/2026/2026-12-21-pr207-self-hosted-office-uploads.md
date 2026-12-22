---
pr: 207
title: "fix(uploads): process Office files on a self-hosted stack"
date: 2026-12-21
area: "uploads"
crates:
  - "docx_unzip_handler"
  - "convert_service"
  - "rox_aws_config"
paths:
  - ".github/workspace-dep-closures.json"
  - "Cargo.lock"
  - "apps/web/src/features/block-canvas/core/json-canvas.test.ts"
  - "apps/web/src/features/block-canvas/core/json-canvas.ts"
  - "apps/web/src/features/block-canvas/core/load-document.ts"
  - "apps/web/src/features/block-spreadsheet/views/UploadedWorkbook.test.tsx"
  - "apps/web/src/features/block-spreadsheet/views/UploadedWorkbook.tsx"
  - "apps/web/src/features/block-unknown/core/text-preview.test.ts"
  - "apps/web/src/features/block-unknown/core/text-preview.ts"
  - "apps/web/src/features/drive-view/views/UnknownDetail.test.tsx"
  - "apps/web/src/features/drive-view/views/UnknownDetail.tsx"
  - "crates/aws/rox_aws_config/AGENTS.md"
  - "crates/aws/rox_aws_config/src/lib.rs"
  - "docker/Dockerfile.convert_service.prebuilt"
  - "docker/docker-compose.yml"
  - "docs/guides/production-rox-one.md"
  - "infra/self-hosted/notification.toml"
  - "services/convert_service/AGENTS.md"
  - "services/convert_service/src/main.rs"
  - "services/docx_unzip_service/AGENTS.md"
  - "services/docx_unzip_service/Cargo.toml"
  - "services/docx_unzip_service/src/bin/local_worker.rs"
  - "services/docx_unzip_service/src/context.rs"
  - "services/docx_unzip_service/src/lib.rs"
  - "services/docx_unzip_service/src/local_sqs.rs"
  - "services/docx_unzip_service/src/local_sqs/test.rs"
  - "services/docx_unzip_service/src/main.rs"
  - "services/websocket_service/AGENTS.md"
  - "services/websocket_service/CLAUDE.md"
  - "services/websocket_service/src/index.ts"
  - "services/websocket_service/src/jobs.test.ts"
  - "services/websocket_service/src/jobs.ts"
severity: user-facing
source: written
---

# fix(uploads): process Office files on a self-hosted stack

[#207](https://github.com/id-2/0-macro/pull/207).

## Symptom

On a self-hosted stack a Word upload failed after 15 seconds, old Office files
were never converted, and Markdown stayed in "processing". Drive showed "No
preview" for an uploaded Excel workbook, and a `.canvas` file from a note app
opened as a schema error.

## Root cause

- The upload job, the unzip step and the job result are managed cloud services
  in production. The self-hosted stack had a stub that answered every message
  with "ping", no unzip step and no converter.
- The Markdown finalizer used the local default address of the sync service,
  which does not work inside a container.
- Drive got its own file detail, and only the older file block kept the switch
  to the workbook viewer.
- JSON Canvas shares the extension and top-level keys with our first canvas
  format, so it was read as a broken file of ours.

## Fix

- A queue-fed worker runs the same unzip handler, the converter runs in its
  LibreOffice image, and the websocket service records and answers upload jobs.
- The finalizer is given the sync service's address.
- Drive's file detail opens the workbook viewer; JSON Canvas is recognized and
  converted.

## How it was found

Uploading one file of each type to a running self-hosted stack.

## Prevention

Tests cover the worker's message format, the job protocol, Drive's choice of
viewer and the canvas conversion. Nothing in CI uploads a file to a whole
self-hosted stack.

## Prior art

[#164](2026-12-21-pr164-self-hosted-storage-links-and-events.md) fixed file
links and upload events on the same stack and left Word uploads out.
