# extension-sdk

## What it is

The author surface of Rox extensions: the types a package's web and server
modules are written against, `defineExtension`, and an in-memory test host.
Built-in packages under `apps/web/src/extensions/<id>/` import it.

## Start here

- `src/index.ts`: `Host`, `HostData`, handler types, `defineExtension`, `HandlersOf`, and sandbox re-exports.
- `src/sandbox/`: `exposeWorkerExtension`, `SandboxUiNode`, and the structured-clone worker guest RPC protocol.
- `src/testing.ts`: `createTestHost`, the in-memory host for package tests.
- `src/generated/manifest.ts`: manifest types from `crates/extensions/extension_manifest`. Generated; never edit.
- `schema/rox-extension.schema.json`: the manifest JSON Schema. Generated; never edit.

## Recipes

- Change a manifest type: change `crates/extensions/extension_manifest`, then run `just gen-extension-sdk-types` in `apps/web`.
- Add a host call: add it to `HostData` and its capability to `DATA_CAPABILITIES` in `testing.ts`; the record type fails to compile until both agree.

## Checks

- `bunx tsc -p packages/extension-sdk/tsconfig.json`
- `just gen-extension-sdk-types` in `apps/web`, then `git diff --exit-code packages/extension-sdk`: a diff means `src/generated` or `schema` is stale. CI's specta step does not cover this package.

## Gotchas

- `defineExtension` checks handler names and kinds only for a manifest typed `as const`. A JSON import widens to `Record<string, Handler>`; the Rust validator still checks names (`handler_missing`).
- The test host does not deduplicate events or calls: a package test emits the same `eventId` twice to prove its handler is idempotent.
- The test host validates nothing about the manifest. Run the manifest through `extension_manifest` for that.
- Rendered handlers are typed as `(props) => unknown` so the SDK has no solid-js dependency.
