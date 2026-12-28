# analytics_client

## What it is

Sends analytics events to Google Analytics, Meta and PostHog from the backend.

## Start here

- [src/lib.rs](src/lib.rs)

## Gotchas

- PostHog never gets an email: `src/providers/posthog/person_id.rs` hashes user
  ids and addresses in every event. The web app's `personId.ts` and
  `rox_entrypoint`'s `hashed_emails.rs` must give the same value.

## Checks

- `just rust-test -p analytics_client`
