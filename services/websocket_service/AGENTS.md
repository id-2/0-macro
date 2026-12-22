# websocket_service

## What it is

The job websocket of a local or self-hosted stack. Production uses a managed
gateway with a Lambda behind it.

## Scope

- Owns: starting a Word upload job for the browser (`UploadJob` row and job id)
  and telling it when the job is done.
- Not here: the conversion → `services/convert_service`; reading the job →
  `services/docx_unzip_service`, document storage.

## Checks

- `bun test src`

## Gotchas

- Port 6970 accepts job results in the shape of a Lambda invocation and checks no
  caller: never route it through the public proxy.
- Connections are not authenticated, so `src/jobs.ts` bounds open jobs and the
  service purges `UploadJob` rows no document was attached to.
- The message format is the web app's, in
  `apps/web/src/lib/service-clients/service-storage/util/websocketPromiseChain.ts`.
- Any other message is answered with `pong`: the app closes a connection whose
  keep-alive gets anything else.
