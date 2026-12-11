# ses_client

## What it is

Part of shared infrastructure (transactional email). Outbound email
delivery: SES in dev/prod, SMTP when `SMTP_HOST` is set — plaintext
Mailpit locally, or an authenticated TLS relay (e.g. Resend) when
credentials/TLS are configured. Used by `authentication_service` for
invite emails.

## Start here

- `src/lib.rs`: `SesClient`/`Ses` (aliased to `MockSesClient` under `#[cfg(test)]`
  via `mockall::automock`) and the `Transport` enum that picks SES vs. SMTP.
- `src/send_email.rs` / `src/send_email_smtp.rs`: the two delivery paths;
  `SmtpConfig` in the latter owns host/port/credentials/TLS.
- `src/invite_user.rs`: the invite email template and subject.

## Configuration

All variables are optional; SES is used unless `SMTP_HOST` is set.

| Variable | Meaning |
| --- | --- |
| `SMTP_HOST` | SMTP server. Setting it selects SMTP instead of SES. |
| `SMTP_PORT` | SMTP port; defaults to `1025` (Mailpit). |
| `SMTP_USERNAME` | SMTP auth username. Must be set together with `SMTP_PASSWORD`. |
| `SMTP_PASSWORD` | SMTP auth password (for Resend, the API key). |
| `SMTP_TLS` | `starttls`, or `implicit`/`tls`. Default: `starttls` when credentials are set, plaintext when none. |

Resend on port 587 uses STARTTLS: `SMTP_HOST=smtp.resend.com`,
`SMTP_PORT=587`, `SMTP_USERNAME=resend`, `SMTP_PASSWORD=<api key>`,
`SMTP_TLS=starttls`. Providers that take SMTPS directly (usually port 465)
use `SMTP_TLS=implicit`.

With only `SMTP_HOST`/`SMTP_PORT` (Mailpit) the transport stays plaintext
with no auth, as before. Secrets are only read from the environment
(including `APP_SECRETS_JSON`) and never logged.

## Scope

- Owns: choosing and driving the email transport, and the invite-email template.
- Not here: other transactional email templates (those compose their own HTML
  and call `send_email`).

## Boundaries

- Depends on: `macro_env_var` (the `SMTP_*` env vars).
- Used by: `authentication_service`.

## Recipes

- Send a new kind of email: build its HTML, call `Ses::send_email` (or
  `invite_user` as a template) — don't add a new transport branch per email kind.

## Checks

- `cargo test -p ses_client` (`SQLX_OFFLINE` unset).

## Gotchas

- `#[cfg(test)] pub use MockSesClient as Ses` means tests always get the mock;
  there is no way to exercise the real `SesClient` type under `cargo test`.
- `builder_dangerous` (plaintext, no auth) is only for the Mailpit case with no
  credentials and no TLS; authenticated/encrypted delivery uses
  `starttls_relay` or `relay`.
- Partial credentials (only one of username/password) are ignored with a
  warning, leaving the transport plaintext.
- `SmtpConfig`'s `Debug` redacts the password; don't log the config fields
  manually.

## Related

- Rules: `.agents/rules/config-and-service-urls.md`
