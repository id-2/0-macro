# Production deployment rules — Rox on `app.rox.one`

This document is the deployment contract for the Rox production stand. It is not a
local development guide. Every rule below is required for a production rollout.

## 1. Topology

- Host: Scaleway `GP1-XS` (4 vCPU / 16 GB RAM, 150 GB block volume), public IP
  `<scaleway-public-ip>`, hostname `rox-5users`.
- Public entrypoint: Cloudflare Tunnel `rox-one-app` (account `T`), not an
  inbound public port. The tunnel ingress is:
  - `app.rox.one` → `https://localhost:8090` (origin Caddy in the stack)
  - fallback `http_status:404`
- The Docker Compose stack listens on `127.0.0.1:8090`; ports 80/443 and 8090 are
  **not** opened in the Scaleway security group. Only SSH (22) is public.
- Tailscale node `rox-one-node` (`<tailscale-ip>`) is joined to the tailnet with
  SSH and exit-node advertisement. IP forwarding is enabled in
  `/etc/sysctl.d/99-tailscale.conf`.
- `cloudflared` runs as the systemd unit `cloudflared.service` with the named
  tunnel token from `/opt/rox-stack/production.env` (never commit it).

## 2. Autostart and process ownership

- `rox-stack.service` (`/etc/systemd/system/rox-stack.service`) runs
  `/opt/rox-stack/start.sh` on boot. The script:
  1. sources `/opt/0-macro/infra/local/generated/macro/local.generated.env`;
  2. sources `/opt/rox-stack/production.env`;
  3. runs `docker compose` with all three files:
     `docker/docker-compose.yml`,
     `infra/local/generated/macro/docker-compose.override.yml`,
     `infra/local/generated/macro/docker-compose.prod.yml`.
- All containers have Docker restart policy `unless-stopped`. This is required:
  the Compose stack has dependency races at boot and Docker must retry exited
  services.
- `cloudflared.service` is enabled and starts before/after Docker; it is
  independent of the stack.
- Do not run `run_local` in production. It can regenerate compose files and
  restart/rebuild the stack. Use `/opt/rox-stack/start.sh` or
  `systemctl restart rox-stack`.

## 3. Secrets

- Production secrets live only in `/opt/rox-stack/production.env`, mode `0600`.
  The file is sourced by `start.sh` and must never be committed.
- Required values:
  - `RESEND_API_KEY` — Resend transactional email key for `rox.one`.
  - `ROX_API_KEY` — Rox AI gateway key used by the default model.
  - `ROX_API_BASE=https://api.rox.one/v1`.
  - `GROQ_API_KEY` / `GROQ_API_BASE` — required by the document-storage
    dictation path in the local stack.
- `production.env` is interpolated into `docker-compose.prod.yml`:
  - `authentication-service`: `SMTP_HOST=smtp.resend.com`, `SMTP_PORT=587`,
    `SMTP_USERNAME=resend`, `SMTP_PASSWORD=${RESEND_API_KEY}`,
    `SMTP_TLS=starttls`.
  - `document_storage_service` and `agent_harness_service`: `GROQ_API_KEY`,
    `GROQ_API_BASE`.
  - `agent_harness_service` and `ai_editing_worker`: `ROX_API_KEY`,
    `ROX_API_BASE`. The editing worker needs no other AI key for documents and
    spreadsheets; canvas edits still need the vendor keys.
- Set `USER_HOSTS_PUBLIC_ONLY=true` on `document_storage_service` and
  `agent_harness_service`. The host runs `ENVIRONMENT=local`, where users' MCP
  servers and webhooks may otherwise reach the stack's internal addresses. With
  it, webhook endpoints must use HTTPS; the stack's own MCP and preview
  services stay reachable.
- Never put the Rox API key, Resend key, tunnel token, or JWT secrets into the
  repository, the frontend bundle, screenshots, or logs. The frontend receives
  only non-secret deployment settings.

## 4. Domain and TLS

- Authoritative DNS for `rox.one` is in Cloudflare account `T`; the record is a
  proxied `CNAME` `app.rox.one` → `rox-one-app.cfargotunnel.com`.
- Cloudflare terminates TLS. The origin Caddy uses the tunnel's `noTLSVerify`
  origin request; do not expose an origin certificate or open 80/443.
- Preserve the public `Host: app.rox.one` through the tunnel. Do not set
  `httpHostHeader` to a loopback hostname. The generated local proxy applies
  its permissive development CORS only to requests addressed to `localhost`,
  `*.localhost`, `127.0.0.1`, or `::1`. Public hostnames must retain the upstream
  services' origin allowlist and preflight handling. The public web app uses
  the same origin as its API. Native clients use `tauri://localhost`,
  `http://tauri.localhost`, or `https://tauri.localhost` depending on platform.
  The sync worker has a separate origin allowlist and must accept these native
  origins before removing the old public proxy overlay. Its local upstream
  origin normalization is limited to loopback and same-origin requests;
  unrelated public origins must reach the worker unchanged and be rejected.
- If the tunnel must be recreated: create it in the **same Cloudflare account as
  the authoritative `rox.one` zone**, set the ingress above, point the CNAME at
  it, and install the tunnel token on the host with
  `cloudflared service install <token>`.
- Purging the Cloudflare cache is required after deploying changed static
  assets when a stale response is observed. The `app.rox.one` zone token can
  purge via `/zones/<zone>/purge_cache`.

## 5. Email

- Resend is the production SMTP provider. `rox.one` is a verified Resend domain.
  The OTP login sender is `Rox <welcome@rox.one>`, delivering a branded Russian
  HTML + plain-text multipart email.
- Passwordless login codes are sent by `authentication_service` through its
  `ses_client` SMTP transport, not by FusionAuth's mailer. The transport uses
  STARTTLS and SMTP auth from the env above. Do not remove the
  `ctx.ses_client.send_email(...)` call in
  `services/authentication_service/src/api/login/passwordless.rs`.
- FusionAuth's tenant email configuration may still exist for other flows; keep
  `security=TLS` with port 587 for STARTTLS if FusionAuth sends mail. The
  passwordless template is not the delivery path.
- Verify a real message after any mail change: call
  `POST /auth/login/passwordless` with a real address and confirm the Resend
  dashboard reports `delivered`.

## 6. AI defaults

- The default and free model is `rox/rox-r1-max`.
- The provider segment is `rox`; its OpenAI-compatible base URL is
  `https://api.rox.one/v1`.
- `ROX_API_KEY` enables the provider; if it is unset, the service logs a
  warning and `rox/` ids do not route. The model is not usable without it.
- Do not hardcode the API key in Rust, TypeScript, compose files, or docs.
- When the default model changes, update all of these together:
  - `crates/chat/src/domain/models/model_access.rs`
  - `apps/web/src/lib/core/component/AI/constant/model.ts`
  - `apps/web/src/lib/service-clients/service-cognition/generated/schemas/freeTierModel.ts`
  - `crates/agent_inmem/src/domain/models.rs`
  - the generated OpenAPI snapshot.

## 7. Onboarding and payments

- The features slide ("Which features do you want to try first?"), the
  security/trust slide (`security`, a16z/$30M+), and the Pro plan screen
  ("Get more with Pro.", "Continue with Free") are removed from both the
  public signup journey and signed-in onboarding. They must not be
  reintroduced through a route, saved step, or legacy deep link.
- Onboarding always finishes on the free plan. No Stripe checkout is called from
  onboarding, and `finishPremium`/`startPremiumCheckout` are not onboarding
  paths.
- Legacy saved steps are migrated: `handle`/`vision`/`security` → `welcome` (when the viewer has no handle) or `work` (when the viewer already has a handle), `plan` → `team` (or `routines` when the team is skipped). Never restore a removed step.
- Signed-in onboarding combines workspace accent selection and `@rox.one` handle claiming (when `!viewer.handle`) on the `welcome` screen, always uses the light Lapis blue palette (`#e8eef6`) with Sky Blue default accent, and hides the top-right `Пропустить` bypass button.
- Completion must remain resilient: `POST /cognition/onboarding/complete` and
  the tutorial PATCH must succeed before the app leaves onboarding. The
  previously observed "Couldn't finish setup" was a crash-looping
  `agent_harness_service`; ensure the harness is healthy after deploy.

## 8. Language and branding

- All sign-in/auth screens (`Welcome to Rox`, email entry, 6-digit OTP verify,
  username claim, passkey steps) are English, with no top-right toast toggle.
  Post-authentication onboarding slides remain Russian. Keep brand and product
  names (Rox, Google, Microsoft, GitHub, OpenAI, Anthropic, etc.) in their
  original form.
- The brand icon is `apps/web/public/rox-mark.png` (the 1024×1024 Rox macOS
  icon). It must fill its rounded-square/circular container edge-to-edge with
  `object-fit: cover`; never render it as a small centered image.
- The build currently emits the mark URL as `/approx-mark.png`; the deployed
  static root must contain both `/rox-mark.png` and `/approx-mark.png` aliases.
  The Caddyfile must serve both root paths from `/srv/frontend`.
- The current self-hosted build uses development routing; the required build
  command is in §10. This does not authorize returning login codes to a public
  client. Keep the authentication service's default `rate_limit` feature and
  omit `return_passwordless_code` and `no_rate_limit` from a public build.
  Frontend build mode alone does not prove which backend features are running.

## 9. Local-stack prerequisites

These are required by this self-hosted stack and are not production SaaS
defaults:

- FusionAuth must contain a `google_gmail` identity provider or the harness
  crashes at startup with "no identity provider found". The stand uses a
  placeholder provider when no real Google client is configured. Recreate it
  after a fresh FusionAuth database if the harness crash-loops.
- `INTERNAL_API_SECRET_KEY` and the other generated local values must be
  exported before `docker compose` interpolation. `start.sh` sources
  `local.generated.env` for this reason.
- The local stack uses LocalStack (SQS/DynamoDB/S3), MinIO, Mailpit and stubs for
  external integrations. This is a dev/self-host stack, not a hardened
  multi-tenant production environment.

### File storage

- Set `LOCAL_S3_ACCESS_KEY_ID` and `LOCAL_S3_SECRET_ACCESS_KEY` for every service
  that reads or writes files, and give the storage container the same pair as
  `AWS_ACCESS_KEY_ID` and `AWS_SECRET_ACCESS_KEY`. The generated compose file
  sets a test pair published in this repository; override it. Never deploy a build
  that predates these settings: it falls back to that key and loses file access.
- With the pair set, the services sign file links. Give
  `document_storage_service`, `agent_harness_service`, `email_service` and
  `email_pubsub_workers` their CloudFront signer keys, and run
  `infra/self-hosted/storage_gate.py` with the same keys.
- Add the routes in `infra/self-hosted/storage-routes.caddy` to the proxy by
  hand; no generated Caddyfile has them. For `/local-storage/*`, a link with
  `X-Amz-Signature` goes to the storage with its inner `Host` and no `X-Forwarded-Host`, a link with
  `Key-Pair-Id` goes to the gate, and anything else gets 403.
- Call recordings are written by the external call provider. Give it a separate
  key limited to the recording bucket (`CALL_RECORDING_S3_ACCESS_KEY`,
  `CALL_RECORDING_S3_SECRET`), and set `CALL_RECORDING_S3_ENDPOINT` to the public
  origin without a path: the provider signs the whole path, so a prefix breaks
  the signature. Cloudflare rewrites `Accept-Encoding`, which the provider also
  signs, so the proxy must set it back to `identity` on that route.
- The storage does not send S3 events. Mount `infra/self-hosted/notification.toml`
  into it and run `infra/self-hosted/storage_events.py` with `BUCKET_QUEUES` for
  the document and static file buckets. Without them an upload is stored but
  stays in "processing". The storage gives up on an event after 10 attempts;
  copy the object over itself to report it again.
- Word and legacy Office files (`.docx`, `.doc`, `.xls`, `.ppt`) need two more
  services with the same environment as the other workers:
  - `docx_unzip_local_worker` with `DOCX_UPLOAD_QUEUE_URL`, a queue that
    `BUCKET_QUEUES` fills from the `docx-upload` bucket;
  - `convert_service`, in an image built from the `base` stage of
    `docker/Dockerfile.convert_service.prebuilt`, with
    `LOK_PATH=/app/lok/instdir/program`. Limit its memory and keep
    `QUEUE_MAX_MESSAGES` low: each conversion is a LibreOffice process.
- Both send a finished Word upload to the browser through `websocket_service`:
  set `LOCAL_LAMBDA_URL=http://websocket-service:6970` and any
  `WEB_SOCKET_RESPONSE_LAMBDA` name. `websocket_service` needs `DATABASE_URL`,
  because document storage looks the upload job up in the database.
- Give `convert-service-queue` a visibility timeout above the longest conversion
  and a short retention, so a file that can't be converted is given up.
- `document_upload_finalizer` needs `OVERRIDE_SYNC_SERVICE_URL`, or Markdown
  uploads stay in "processing". It also reports each finished upload to document
  storage for search, so it needs `DOCUMENT_STORAGE_SERVICE_AUTH_KEY` (it does
  not start without it) and `OVERRIDE_DOCUMENT_STORAGE_SERVICE_URL`.
- After a change, upload and open a file in Drive, then record a call with two
  participants and play it back. A call where nobody publishes sound or picture
  leaves no recording.

## 10. Build and deploy

### Frontend: an explicit, version-pinned operation

Use `tooling/rox-automation/rox_automation/release.py` from an approved control
checkout that the build user cannot modify, and run outside the build checkout.
It is an adapter for the existing controller, not another scheduler.
It does not authorize or merge PRs. Before calling it, the controller must bind
the current approved task, independent review and passing required checks to
the exact PR head and merge result. A stale approval, foreign PR, stop flag,
missing access, or unfinished prerequisite blocks release.

Keep one local JSON configuration outside the repository. Use actual values
read from the serving container's bind mount; these are illustrative paths:

```json
{
  "live": "/srv/rox/frontend",
  "releases": "/var/lib/rox/frontend-releases",
  "lock": "/run/lock/rox-frontend.lock",
  "container": "frontend-proxy",
  "mount": "/srv/frontend",
  "origin": "https://app.example.com"
}
```

All six shown fields are required; an optional `"state"` field may specify an
explicit publisher-owned directory for recovery snapshots and publication
receipts (defaulting to `<live-parent>/release-state`, separate from both
`live` and `releases`). No credential, token, database URL, environment
file, or shell command belongs in this file. The directories, publisher state
parent, and lock parent must already exist. The release tree, publisher state
tree, and live tree must be separate, without symlinks in their paths, and the
publisher state hierarchy must be owned by the publisher with `0700` state
directories so the unprivileged build user cannot tamper with rollback state.
Docker inspection must confirm the running container
and exact bind mount before a serving-directory operation.

Create `releases/<release-id>/source` as a **clean detached Git worktree** of the
full, authorized merge SHA. Keep the original service checkout untouched. The
release ID is unique; reuse never creates a second snapshot. Set the following
operator variables to the approved control checkout, local configuration,
release source, and full SHA; they are command arguments, not daemon settings:

```sh
export PYTHONPATH="$ROX_CONTROL_CHECKOUT/tooling/rox-automation"

python3 -m rox_automation.release --config "$ROX_RELEASE_CONFIG" build \
  --source "$ROX_RELEASE_SOURCE" --sha "$ROX_RELEASE_SHA"

python3 -m rox_automation.release --config "$ROX_RELEASE_CONFIG" inspect \
  --source "$ROX_RELEASE_SOURCE" --sha "$ROX_RELEASE_SHA"
```

Build as an unprivileged build user with the locked Nix toolchain available.
Do not source `production.env`. The adapter constructs a new child environment,
discards the Nix shell hook and inherited runtime credentials, and keeps logs
and build configuration private. This is environment isolation, not a
filesystem sandbox; the build user must not have access to production secrets.

The build runs a frozen filtered Bun install, all ten Wasm recipes sequentially,
then the canonical `just bundle development` with the configured local backend
origin and `VITE_LOCAL_STACK`, `VITE_LOCAL_SERVERS`, and `VITE_LOCAL_ONLY` flags.
`VITE_AI_EDITING_WORKER_URL=/ai-editing` keeps AI document edits on the same
origin; without it the web client calls a worker outside the deployment.
This self-hosted mode deliberately differs from the upstream SaaS build.
Product events are off unless the build gets `--posthog-key`; see the
[PostHog runbook](../runbooks/posthog.md).
The package recipe produces the hashed cache JavaScript, Wasm, and compressed
sidecar together; do not copy a separate legacy Wasm directory over it. The
icon alias is checked as part of the same artifact.

The build limits compilation parallelism to three and reserves 3 GiB of disk,
checked during long subprocesses. A fresh isolated Nix/Cargo build can require
much more disk and memory than an incremental build: provision headroom and run
under the host's CPU/memory limits before activating the adapter. The standard
bundle recipe has an 8 GiB JavaScript heap. A resource failure stops only this
build's process group and records its exit code. It does not change serving
files or delete older releases. Full toolchain builds and host resource limits
must be accepted on the target host; unit tests do not establish them.

`frontend-build.json` binds successful completion to the full SHA, Git tree,
public origin, actual bundle build number, and digest of every artifact file. Retain it with
the private logs. A failed or interrupted build requires inspection and a fresh
release directory; it is never silently resumed or treated as publishable.

Capture `currentIndexSha256` from `inspect` as `ROX_EXPECTED_INDEX`. During the
first cutover from a legacy manual build whose `bundle-manifest.json` recorded a
7–12 character short SHA (`git rev-parse --short HEAD`), `inspect` accepts that
predecessor and reports `"exactPredecessorSha": false`; confirm the live build
identity manually before publishing, while every new candidate artifact still
requires a full 40-character `gitSha`. Review that preflight identity, then use
a privileged publisher with access to Docker and the existing serving directory:

```sh
python3 -m rox_automation.release --config "$ROX_RELEASE_CONFIG" publish \
  --source "$ROX_RELEASE_SOURCE" --sha "$ROX_RELEASE_SHA" \
  --expected-index "$ROX_EXPECTED_INDEX"

python3 -m rox_automation.release --config "$ROX_RELEASE_CONFIG" verify \
  --source "$ROX_RELEASE_SOURCE" --sha "$ROX_RELEASE_SHA"
```

The optional [Release QA controller](release-qa.md) can independently check a
fixed suite of public routes against this publication. It holds the same lock,
keeps its own outcome ledger, and does not replace the daemon verification receipt.

A live build whose manifest `gitSha` is a label instead of a commit has no Git
identity, so `inspect` refuses it by default. Its bytes are then the only
identity it has, and may be the only copy of that version. Confirm in the
serving directory which build it is, find and save its source if it exists,
then name the exact label:

```sh
python3 -m rox_automation.release --config "$ROX_RELEASE_CONFIG" inspect \
  --source "$ROX_RELEASE_SOURCE" --sha "$ROX_RELEASE_SHA" \
  --live-label "$ROX_LIVE_LABEL"
```

The result reports `"currentIdentity": "content"` and `currentPayloadSha256`, a
digest of every live path, size and hash. Pass that digest to `publish` as
`--expected-payload` together with `--expected-index`. Publication refuses such
a predecessor without the digest, or if any live file changed since the review.
It snapshots the reviewed files before the first write and records the label and
digest as `predecessor` in the receipt, so `rollback` restores exactly those
files. A manifest without a `gitSha` stays blocked.

Publication holds one filesystem lock, checks the exact artifact, current
index, and live `index.html`/`bundle-manifest.json` `rox-bundle-build`
consistency, refuses to proceed if any release for the target remains in an
interrupted `prepared` state, preserves a verified `previous-frontend` snapshot
including ownership and modes, and writes a durable `frontend-publish.json`
receipt under `<state>/<release-id>/` (outside the build user's `releases/`
tree) before changing serving files. It copies assets atomically, retains prior
hashed assets, and switches `index.html` last. It preserves the existing bind
mount and requires no proxy restart. A retry returns the existing receipt only
if the source, artifact, live files, and snapshot still match; an incomplete
receipt requires inspection or rollback.

Git inspection runs as the release checkout owner, retaining Git's ownership
checks. A root publisher drops to that owner's UID and primary group and clears
supplementary groups before starting Git, so a repository-local filter cannot
inherit publisher privileges. A different non-root publisher fails closed.
The unprivileged build account must own its checkout and have a local account
entry. The two-user handoff still needs a real host check; its regression is
skipped when the test runner cannot create distinct ownership.

The publisher reserves 1 GiB beyond its conservative copy budget on each
affected filesystem. Do not use `rsync --delete`: clients with an older index
may still need the previous hashed assets. Retention cleanup is a separate,
explicit operation after the rollback and client-cache windows have expired.

### Rust services remain a separate release scope

```sh
nix develop --command bash -lc '
  nice -n 19 taskset -c 0,1 \
  cargo build -p authentication_service -p agent_harness_service
'
docker restart macro-authentication-service-1 macro-agent_harness_service-1
```

Do not restart services as part of a frontend-only release. After an authorized
service change, verify its health and user flow separately. Purge only when
stale edge bytes are actually observed, then repeat verification.

For this CORS change, first rebuild and restart every public Rust service that
uses `rox_cors` so its compiled allowlist includes the HTTPS Tauri origin;
rebuilding only authentication and the harness is insufficient. Preserve the
production feature selection described above. If a service overrides
`ALLOWED_ORIGINS`, review that explicit allowlist too: changing the defaults
does not override it. Also rebuild and update the sync and AI-editing worker
images with their native origin allowlists before updating the proxy; retain
the persistent `sync_state` volume. Do not restart an old image and assume its
compiled worker changed. AI editing uses a document grant in the request body,
so it grants CORS to known origins without enabling credentialed CORS.
For a proxy policy change, review the diff of the generated Caddyfile against
the version mounted by the running proxy, validate it with that Caddy version,
and retain a copy for rollback. Update only the proxy configuration and reload
or restart that service. Do not run `run_local` to apply a production CORS fix;
it can rebuild unrelated services and enable development authentication
features. Updating source alone does not update an already generated Caddyfile.

## 11. Required verification

`verify` checks the public index, manifest, version, entry module, cache
JavaScript/Wasm, and icon bytes against the published artifact. It requires
the expected MIME types, hashes and sizes, normal HTTPS validation, and no
redirects. HTTP 200 alone is insufficient: an SPA fallback can return HTML for
a missing script or Wasm file. An edge 403 or unreachable origin leaves
verification blocked; do not disable TLS checks or call it a successful release.

The resulting `frontend-verification.json` records the checked origin and means
**public static files match**. A new failed attempt replaces its previous
success state. Each HTTP request has at most 60 seconds of wall time, including
connection, headers, and body framing, and is limited to the remaining
five-minute verification budget. Run the Unix CLI in its own main process;
verification refuses a worker thread, an existing alarm, or a blocked alarm
signal instead of weakening the deadline.
It does not establish authentication, backend health, or product acceptance.
Verify `/auth/health` and other changed service endpoints separately. In a
normal browser, open the public manifest and confirm its full SHA/build, then
run the task's acceptance scenario against that same version. Record real
platforms, actual outcomes, and untested cases in the task. A restored snapshot
must pass public and user-flow verification as well.

Verify CORS with an unauthenticated health request and no cookies:

```sh
curl -fsS -D - -o /dev/null \
  -H 'Origin: https://example.invalid' https://app.rox.one/auth/health
curl -fsS -D - -o /dev/null -X OPTIONS \
  -H 'Origin: https://example.invalid' \
  -H 'Access-Control-Request-Method: GET' https://app.rox.one/auth/health
```

Neither response may grant credentialed cross-origin access to the unexpected
origin. The origin service should omit `Access-Control-Allow-Origin` for it;
an edge containment that only removes `Access-Control-Allow-Credentials` is
temporary and does not replace the proxy fix. Repeat with the public web origin
and all three native origins above and confirm the expected exact
`Access-Control-Allow-Origin` and `Access-Control-Allow-Credentials: true`.
Health success alone verifies neither a login session nor database readiness.

Then in a browser with a fresh account:
1. Login screens are English; email code flow opens.
2. Workspace intro uses the light Lapis blue palette with Sky Blue default accent, shows the full-bleed Rox icon (not a broken image), and has no top-right `Пропустить` button.
3. When the user has no `@rox.one` handle yet, the username claim input with the `@rox.one` pill appears on the Workspace intro (`welcome`) screen; submitting `Начать →` saves the accent, claims the handle (without failing on `ALREADY_INITIALIZED` or reader-only 503), and advances straight to inbox connection (`work`) without a separate `handle` or `security`/features slide.
4. No Pro/Stripe screen appears at any point.
5. The routines screen finishes into `/app/home` without
   "Не удалось завершить настройку".
6. The composer shows `Rox R1 Max`, not the old `GPT OSS 120B`.

## 12. Rollback

For a frontend regression or interrupted publication, use the same source,
full SHA, and configuration that produced the publication receipt:

```sh
python3 -m rox_automation.release --config "$ROX_RELEASE_CONFIG" rollback \
  --source "$ROX_RELEASE_SOURCE" --sha "$ROX_RELEASE_SHA"

python3 -m rox_automation.release --config "$ROX_RELEASE_CONFIG" verify \
  --source "$ROX_RELEASE_SOURCE" --sha "$ROX_RELEASE_SHA"
```

Rollback validates the snapshot, refuses an unrelated newer live index or
concurrent file change, restores ownership/modes, and switches the prior index
last. New hashed assets remain available. It also handles `prepared` receipts
whose metadata switch was interrupted. A repeated rollback verifies the
already-restored version instead of making another snapshot. Do not edit the
receipt to force a refusal through.

Do not switch DNS/tunnels or restart the proxy to roll back frontend files.
For an independently authorized Rust-service rollback, restore its captured
binary version and restart only the affected services. Keep production secrets
out of Git and out of release artifacts in every case.

### Activation boundary

The daemon's [review sequence](linear-slack-automation.md#review-merge-release-next-task)
can start these commands once per merge SHA through `ROX_RELEASE_CMD`. It is off
by default. Before enabling unattended execution, accept the installed intake
version, single dispatcher, claim fencing, review/CI gates, authorized host
access, host resource limits, and a complete release/verification/recovery run.
Missing evidence leaves the release blocked; adding a schedule does not satisfy
this boundary. The adapter neither grants access nor changes existing ACLs.
