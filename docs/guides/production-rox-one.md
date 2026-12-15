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
  - `agent_harness_service`: `ROX_API_KEY`, `ROX_API_BASE`.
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

## 10. Build and deploy

Web bundle (run on the server, from `/opt/0-macro/apps/web`):

```sh
nix develop --command bash -lc '
  cd apps/web &&
  MODE=development NODE_ENV=production \
  VITE_LOCAL_BACKEND_ORIGIN=https://app.rox.one \
  VITE_LOCAL_STACK=true VITE_LOCAL_SERVERS=ALL VITE_LOCAL_ONLY=true \
  NODE_OPTIONS=--max-old-space-size=4096 \
  nice -n 19 taskset -c 0,1 bun run build
'
```

Then:

```sh
# The cache WASM package is generated, not committed.
mkdir -p apps/web/dist/wasm
cp -a apps/web/src/lib/graphql-cache/wasm/. apps/web/dist/wasm/
rsync -a --delete apps/web/dist/ infra/local/generated/macro/frontend/
# Keep the emitted alias.
cp infra/local/generated/macro/frontend/rox-mark.png \
   infra/local/generated/macro/frontend/approx-mark.png
docker restart macro-proxy-1
```

Rust services:

```sh
nix develop --command bash -lc '
  nice -n 19 taskset -c 0,1 \
  cargo build -p authentication_service -p agent_harness_service
'
docker restart macro-authentication-service-1 macro-agent_harness_service-1
```

After deploy, purge stale Cloudflare cache if needed and verify §11.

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

Run all of these after a deploy:

```sh
curl -fsS -o /dev/null -w 'app %{http_code}\n' https://app.rox.one/app/
curl -fsS -o /dev/null -w 'auth %{http_code}\n' https://app.rox.one/auth/health
curl -fsS -o /dev/null -w 'wasm %{http_code} %{size_download}\n' https://app.rox.one/wasm/cache_wasm.js
curl -fsS -o /dev/null -w 'icon %{http_code} %{size_download}\n' https://app.rox.one/approx-mark.png
```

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

- The previous `app.rox.one` tunnel (`rox-web-dallas`) remains in Cloudflare.
  Reverting the CNAME to that tunnel and its old ingress restores the prior app.
- Revert the web bundle by restoring the previous
  `infra/local/generated/macro/frontend/` snapshot, then restart
  `macro-proxy-1`.
- Revert Rust services by restoring the previous `/opt/0-macro/target/debug`
  binaries and restarting the two services.
- Keep `/opt/rox-stack/production.env` out of Git in every case.
