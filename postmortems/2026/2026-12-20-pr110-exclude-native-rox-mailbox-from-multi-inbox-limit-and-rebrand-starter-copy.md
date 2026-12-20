---
pr: 110
title: "fix(email,onboarding): exclude native Rox mailbox from multi-inbox limit and rebrand starter copy"
date: 2026-12-20
area: "email,onboarding"
crates:
  - "authentication_service"
  - "document_storage_service"
  - "document_storage_service_client"
  - "email_core"
  - "email_service"
  - "shared_types"
  - "web"
paths:
  - "apps/web/tests/view-parity/views.ts"
  - "crates/clients/services/document_storage_service_client/src/document.rs"
  - "crates/email/email/core/src/inbox_entitlement.rs"
  - "crates/types/models/shared_types/src/document_storage_service_internal.rs"
  - "docs/agent-guide/login.md"
  - "docs/agent-guide/onboarding.md"
  - "postmortems/2026/2026-12-20-pr110-exclude-native-rox-mailbox-from-multi-inbox-limit-and-rebrand-starter-copy.md"
  - "services/authentication_service/src/outbound/microsoft/repository.rs"
  - "services/authentication_service/src/service/user/support_channel_welcome.rs"
  - "services/authentication_service/src/service/user/support_channel_welcome/test.rs"
  - "services/document_storage_service/src/api/documents/initialize_starter_docs.rs"
  - "services/document_storage_service/src/api/documents/initialize_user_documents.rs"
  - "services/document_storage_service/src/api/documents/template/advanced_task_features.md"
  - "services/document_storage_service/src/api/documents/template/canvas_template.canvas"
  - "services/document_storage_service/src/api/documents/template/how_we_use_tasks.md"
  - "services/document_storage_service/src/api/documents/template/markdown_template.md"
  - "services/document_storage_service/src/api/documents/template/rox_how_to_guide.md"
  - "services/email_service/src/outbound/imap_connection.rs"
  - "services/email_service/src/outbound/mailbox_init.rs"
  - "services/email_service/src/outbound/mailbox_init/test.rs"
severity: user-facing
source: written
---

# fix(email,onboarding): exclude native Rox mailbox from multi-inbox limit and rebrand starter copy

[#110](https://github.com/id-2/0-macro/pull/110).

## Symptom

Free-tier accounts with a built-in native `ROX` mailbox hit a premature HTTP 402 (`MULTI_INBOX`) paywall when connecting external Gmail, Outlook, or IMAP accounts, and newly seeded starter onboarding documents and support welcome messages still displayed legacy product branding instead of Rox.

## Root cause

`InboxConnectionService::permits_connection` in `email_core::inbox_entitlement` and the PostgreSQL connection-fact queries in `email_service` (`mailbox_init` and `imap_connection`) and `authentication_service` (`PgMicrosoftGrants::connection_facts`) counted all accessible `email_links` rows without excluding `UserProvider::Rox`. Meanwhile, `initialize_starter_docs`, `initialize_user_documents`, starter document templates, and `support_channel_welcome` still contained hardcoded legacy brand strings.

## Fix

Added `counts_toward_inbox_limit`, `count_countable_inboxes`, and `count_countable_provider_tags` in `email_core::inbox_entitlement` so first-party `UserProvider::Rox` links are excluded from external free-plan inbox counts across all four admission paths, and updated starter document titles, templates, support channel welcome copy, view-parity expectations, and onboarding guides to use Rox branding.

## How it was found

Code audit of onboarding provisioning and mailbox connection entitlement gates (ASI-704).

## Prevention

Added unit tests in `email_core::inbox_entitlement`, database integration coverage in `email_service::outbound::mailbox_init`, and a `starter_documents_use_rox_branding` unit test in `document_storage_service::api::documents::initialize_starter_docs`.

## Prior art

None found (searched `inbox_entitlement`, `mailbox_init`, `MULTI_INBOX`, `initialize_starter_docs`, `support_channel_welcome`).
