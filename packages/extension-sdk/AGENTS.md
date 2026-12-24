# extension-sdk

## What it is

The author surface of Rox extensions: the types a package's web and server
modules are written against, `defineExtension`, and an in-memory test host.
Built-in packages under `apps/web/src/extensions/<id>/` import it.

## Start here

- `src/index.ts`: `Host`, `HostData`, handler types, `defineExtension`, `HandlersOf`, and sandbox re-exports.
- `src/sandbox/`: `exposeWorkerExtension`, `SandboxUiNode`, and the structured-clone worker guest RPC protocol.
- `src/testing.ts`: `createTestHost`, the in-memory host for package tests.
- `src/compatibility.ts`: `SDK_VERSION`, `MANIFEST_FORMAT`, `HOST_FEATURES` and `checkCompatibility`, the TypeScript twin of `check_api_fit` in `crates/extensions/extension_manifest`.
- `src/generated/manifest.ts`: manifest types from `crates/extensions/extension_manifest`. Generated; never edit.
- `schema/rox-extension.schema.json`: the manifest JSON Schema. Generated; never edit.

## Recipes

- Change a manifest type: change `crates/extensions/extension_manifest`, then run `just gen-extension-sdk-types` in `apps/web`.
- Add a host call: add it to `HostData` and its capability to `DATA_CAPABILITIES` in `testing.ts`; the record type fails to compile until both agree.
- Add a host feature (such as `documentProvider`): add it to `HOST_FEATURES` in `crates/extensions/extension_manifest/src/version.rs` and `src/compatibility.ts`, and bump `SDK_VERSION` inside 0.2 in both. Never bump to 0.3.0: every catalog release is pinned `below 0.3.0`.
- Add a document provider: a package under `apps/web/src/extensions/` whose test calls `describeDocumentProviderContract` (`apps/web/src/lib/extension-host/tests/document-provider-contract.tsx`). The PR adding it must not change shared chat code (`checks/checks/python/provider_chat_isolation.py` lists the paths).
- Change the compatibility rule: add the case to `crates/extensions/extension_manifest/fixtures/compatibility-cases.json` first; the Rust and TypeScript tests both run it.

## Checks

- `bunx tsc -p packages/extension-sdk/tsconfig.json`
- `bun test` in `packages/extension-sdk`: the shared compatibility table and the signed catalog index.
- `just gen-extension-sdk-types` in `apps/web`, then `git diff --exit-code packages/extension-sdk`: a diff means `src/generated` or `schema` is stale. CI's specta step does not cover this package.

## Gotchas

- `defineExtension` checks handler names and kinds only for a manifest typed `as const`. A JSON import widens to `Record<string, Handler>`; the Rust validator still checks names (`handler_missing`).
- The test host does not deduplicate events or calls: a package test emits the same `eventId` twice to prove its handler is idempotent.
- The test host validates nothing about the manifest. Run the manifest through `extension_manifest` for that.
- Rendered handlers are typed as `(props) => unknown` so the SDK has no solid-js dependency.
