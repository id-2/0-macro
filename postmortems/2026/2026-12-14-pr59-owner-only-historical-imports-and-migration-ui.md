---
pr: 59
title: "feat(mail): add owner-only historical imports and migration UI"
date: 2026-12-14
area: "mail"
crates:
  - "web"
  - "sdk"
  - "s3_client"
  - "core"
  - "outbound"
  - "email_db_client"
  - "rox_db_client"
  - "email_service"
paths:
  - "apps/web/src/features/import-jobs/core/import-job.test.ts"
  - "apps/web/src/features/import-jobs/primitives/import-jobs.test.ts"
  - "apps/web/src/features/mail-import/components/mail-import-panel.tsx"
  - "apps/web/src/features/mail-import/context/contracts.ts"
  - "apps/web/src/features/mail-import/core/mail-import.ts"
  - "apps/web/src/features/mail-import/mail-import-adapter.ts"
  - "apps/web/src/features/mail-import/mail-import.tsx"
  - "apps/web/src/features/mail-import/primitives/import-flow.ts"
  - "apps/web/src/features/mail-import/queries/keys.ts"
  - "apps/web/src/features/mail-import/queries/mail-import-source.ts"
  - "apps/web/src/features/settings/core/settings-search.ts"
  - "apps/web/src/features/settings/email-settings.tsx"
  - "apps/web/src/features/ui-gallery/registry.ts"
  - "apps/web/src/lib/i18n/locales/en.ts"
  - "apps/web/src/lib/i18n/locales/en/mail-import.ts"
  - "apps/web/src/lib/service-clients/service-email/client.ts"
  - "apps/web/src/lib/service-clients/service-email/generated/client.ts"
  - "apps/web/src/lib/service-clients/service-email/generated/schemas/apiDraftInput.ts"
  - "apps/web/src/lib/service-clients/service-email/generated/schemas/apiDraftInputBodyRox.ts"
  - "apps/web/src/lib/service-clients/service-email/generated/schemas/apiDraftOutput.ts"
  - "apps/web/src/lib/service-clients/service-email/generated/schemas/apiDraftOutputBodyRox.ts"
  - "apps/web/src/lib/service-clients/service-email/generated/schemas/apiMessage.ts"
  - "apps/web/src/lib/service-clients/service-email/generated/schemas/apiMessageBodyRox.ts"
  - "apps/web/src/lib/service-clients/service-email/generated/schemas/createImport.ts"
  - "apps/web/src/lib/service-clients/service-email/generated/schemas/importAction.ts"
  - "apps/web/src/lib/service-clients/service-email/generated/schemas/importControl.ts"
  - "apps/web/src/lib/service-clients/service-email/generated/schemas/importCounts.ts"
  - "apps/web/src/lib/service-clients/service-email/generated/schemas/importEntry.ts"
  - "apps/web/src/lib/service-clients/service-email/generated/schemas/importEntryReceivedAt.ts"
  - "apps/web/src/lib/service-clients/service-email/generated/schemas/importErrorResponse.ts"
  - "apps/web/src/lib/service-clients/service-email/generated/schemas/importItem.ts"
  - "apps/web/src/lib/service-clients/service-email/generated/schemas/importItemError.ts"
  - "apps/web/src/lib/service-clients/service-email/generated/schemas/importItemMessageId.ts"
  - "apps/web/src/lib/service-clients/service-email/generated/schemas/importItemState.ts"
  - "apps/web/src/lib/service-clients/service-email/generated/schemas/importItemThreadId.ts"
  - "apps/web/src/lib/service-clients/service-email/generated/schemas/importJob.ts"
  - "apps/web/src/lib/service-clients/service-email/generated/schemas/importState.ts"
  - "apps/web/src/lib/service-clients/service-email/generated/schemas/index.ts"
  - "apps/web/src/lib/service-clients/service-email/generated/schemas/listImportsResponse.ts"
  - "apps/web/src/lib/service-clients/service-email/generated/schemas/mailSnapshot.ts"
  - "apps/web/src/lib/service-clients/service-email/generated/schemas/message.ts"
  - "apps/web/src/lib/service-clients/service-email/generated/schemas/messageBodyRox.ts"
  - "apps/web/src/lib/service-clients/service-email/openapi.json"
  - "apps/web/tests/functional/settings-navigation.spec.ts"
  - "apps/web/tests/functional/settings-navigation/fixture.tsx"
  - "crates/aws/s3_client/src/lib.rs"
  - "crates/aws/s3_client/src/put.rs"
  - "crates/email/email/core/Cargo.toml"
  - "crates/email/email/core/src/lib.rs"
  - "crates/email/email/core/src/mail_import.rs"
  - "crates/email/email/core/src/mail_import/README.md"
  - "crates/email/email/core/src/mail_import/models.rs"
  - "crates/email/email/core/src/mailbox/test.rs"
  - "crates/email/email/core/src/message_source.rs"
  - "crates/email/email/core/src/message_source/test.rs"
  - "crates/email/email/outbound/src/email_pg_repo.rs"
  - "crates/email/email/outbound/src/email_pg_repo/attachment_cleanup.rs"
  - "crates/email/email/outbound/src/email_pg_repo/mail_import.rs"
  - "crates/email/email/outbound/src/email_pg_repo/message_source.rs"
  - "crates/email/email/outbound/src/email_pg_repo/test/all_mail.rs"
  - "crates/email/email_db_client/src/contacts/upsert_message.rs"
  - "crates/rox_db/rox_db_client/migrations/20261211050002_historical_mail_imports.sql"
  - "docs/agent-guide/email.md"
  - "docs/historical-mail-import-plans.json"
  - "docs/historical-mail-import-validation.md"
  - "packages/sdk/generated/email/index.ts"
  - "packages/sdk/generated/email/sdk.gen.ts"
  - "packages/sdk/generated/email/types.gen.ts"
  - "packages/sdk/specs/email.json"
  - "packages/sdk/src/coverage/skipped.ts"
  - "postmortems/2026/2026-12-14-pr59-owner-only-historical-imports-and-migration-ui.md"
  - "rules/ast-grep/ts-feature-components-presentational.yml"
  - "rules/ast-grep/ts-feature-core-pure.yml"
  - "rules/ast-grep/ts-feature-data-no-ui.yml"
  - "rules/ast-grep/ts-feature-layers-use-context.yml"
  - "rules/ast-grep/tsx-feature-components-presentational.yml"
  - "rules/ast-grep/tsx-feature-core-pure.yml"
  - "rules/ast-grep/tsx-feature-data-no-ui.yml"
  - "rules/ast-grep/tsx-feature-layers-use-context.yml"
  - "services/email_service/src/api/context.rs"
  - "services/email_service/src/api/email.rs"
  - "services/email_service/src/api/email/imports.rs"
  - "services/email_service/src/api/swagger.rs"
  - "services/email_service/src/api/test.rs"
  - "services/email_service/src/composition/api.rs"
  - "services/email_service/src/outbound.rs"
  - "services/email_service/src/outbound/email_api/imap/mime.rs"
  - "services/email_service/src/outbound/email_api/imap/mime/test.rs"
  - "services/email_service/src/outbound/mail_import.rs"
  - "services/email_service/src/outbound/message_source.rs"
  - "services/email_service/src/outbound/message_source/test.rs"
  - "services/email_service/src/outbound/mime.rs"
  - ".sqlx/query-0db0e3de371d8cf6e1e959896078cafc5c5a42c8f978dc53f8cc4a3ee37d16a9.json"
  - ".sqlx/query-260192f1a1ffdb8c655eb82ba170fcb37e761ba1458786662b75c884b0fb0388.json"
  - ".sqlx/query-2acc7a92b49e795c21faa63f7cfd30d4585f2332514d31325ac11bcc85ed224e.json"
  - ".sqlx/query-34d2b1aef9059e4485ba6c99ecaa13636f023719a01d8cf8a6d299af7c57e298.json"
  - ".sqlx/query-37bc65c16cc53a3b22301cbf7c2eaba32bd84b9c5caf73b602ee1f9759b6b6a8.json"
  - ".sqlx/query-43095b0634b947711bb299c05ee573d126390231289106f74edd0125c1621b0a.json"
  - ".sqlx/query-43c24192abc6fe9a9cf2db7a1f99d65129e345eeed65ae21039597fa1e5c2c54.json"
  - ".sqlx/query-461198acbd3dbac1ff12574711cd44c5183cb8bdca7eb4e919860e616b9a4410.json"
paths_total: 117
severity: "ci"
source: "written"
---
# feat(mail): add owner-only historical imports and migration UI

[#59](https://github.com/id-2/0-macro/pull/59).

## Symptom

The production Vite bundle for the settings/import browser fixture attempted to resolve a test-only dependency from `ConfirmDialog.test.tsx`. This prevented the real component graph from bundling in a production dependency installation.

Compiling the real email repository against PostgreSQL also rejected the optional source mapping: SQLx inferred non-null Rust fields for the three source columns read through a left join.

## Root cause

The UI gallery's executable `import.meta.glob` matched every component TSX file, including tests and documentation pages. Filtering those names later in `coverageRows` changed the catalog but did not remove the modules from Vite's build graph.

The source query left its outer-joined columns unannotated. Their source-table constraints and the selected query plan do not reliably express the nullability of a missing joined row; an ordinary message can have no stored import source.

## Fix

Exclude test and documentation files in the executable coverage glob itself. Apply the same exclusions to component-source discovery, whose lookup already skipped those paths. Keep the separate documentation page and source registries unchanged; the component catalog still contains the same 67 entries.

Mark the source key, hash and size aliases explicitly nullable with SQLx's `?` syntax. Regenerate the production metadata from the exact query and retain the existing fallback when all three fields are absent.

## How it was found

The actual production fixture build failed while resolving the test module. Inspecting the generated import graph identified the glob; the production fixture then built successfully with the corrected product registry.

The complete email-service build exposed the source-query type mismatch that the earlier isolated checks had not reached. The nullable aliases follow the existing upstream fix for the same SQLx outer-join behavior.

## Prevention

The build-time negative patterns now express the same boundary as the catalog and source lookup. A direct catalog comparison preserved all 67 entries, and the actual production fixture build passed. No new unit test was added for this mechanical discovery change; no automated assertion about the complete module graph is claimed.

The existing PostgreSQL import regression now reads both an imported message with its stored source and a provider message without one. Runtime and exact-query plan results are recorded in the import validation document separately from source review.

## Prior art

For the gallery, none found. Searched `ui-gallery`, `uiComponentModules`, `componentSources`, `import.meta.glob`, `ConfirmDialog.test`, `testing-library`, and gallery/build terms in local postmortems, touched-path history, and merged fix PRs in this repository and its upstream. Local history is shallow.

For source nullability, [upstream PR 9617](https://github.com/macro-inc/macro/pull/9617) uses explicit nullable aliases and absent-contact regressions for columns read through left/lateral joins.
