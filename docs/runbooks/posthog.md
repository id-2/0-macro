# PostHog on a self-hosted stack

Three independent flows go to one PostHog project. Each is off until it is
configured, and each is turned off again by undoing its setting.

| Flow | Sent by | Setting |
| --- | --- | --- |
| Server events | `crates/clients/vendors/analytics_client` | `POSTHOG_API_KEY` of the services |
| Site events | `apps/web/src/lib/analytics/analytics.ts` | `--posthog-key` when the site is built |
| Server traces and metrics | `docker/posthog-collector/config.alloy` | `docker/docker-compose.posthog.yml` and `OTEL_EXPORTER_OTLP_ENDPOINT` |

Use the **project** key (`phc_…`). It is public by design, since the site's
JavaScript carries it, but keep it in the deployment's settings and out of the
repository. Never use a personal key (`phx_…`) here; the site build refuses one.

## What is sent

- A person is the SHA-256 of their user id, the same value in all three flows.
  No email is sent. The hash has no secret in it: someone who can read the
  PostHog project and already knows an address can check whether it is there.
- Screens are never recorded. Clicks carry no page text or attributes, and
  events carry no page title.
- The collector keeps only span attributes that hold an id, a size, a time or a
  category. Log lines, error texts, URLs, SQL and names stay on the machine.
  To let another attribute through, add it to the allowlist in `config.alloy`.
- All traces with an error or longer than two seconds are kept, and a tenth of
  the rest. Metrics are all kept.

A self-hosted stack runs as `ENVIRONMENT=local`, so filter by `local` in PostHog.

## Feature flags

A PostHog project without flags answers "off" to a server that asks it, so
connecting a new project must not make it the flag source. Before setting the
server key, check that the servers read flags from the internal service
(`FEATURE_FLAGS_SOURCE=flagpig` and `OVERRIDE_FLAG_PIG_URL`). A server build
without that setting takes flags from PostHog: don't give it the key.

The site falls back to the defaults in its code for flags the project lacks.

## Turn it on

Do the steps one at a time and check each before the next.

1. **Traces and metrics.** Put `POSTHOG_API_KEY` in the environment compose is
   started with, and start only the collector:

   ```sh
   docker compose <the stack's -f files> -f docker/docker-compose.posthog.yml \
     up -d --no-deps posthog-collector
   ```

   Then set `OTEL_EXPORTER_OTLP_ENDPOINT=http://posthog-collector:4317` in the
   env file the Rust services load and recreate them by name with `--no-deps`.
   Traces appear about 40 seconds after a request.
2. **Server events.** Set `POSTHOG_API_KEY` for the services, remove an
   `OVERRIDE_POSTHOG_URL` that points nowhere, and recreate them. Check a
   flagged feature as well as an event.
3. **Site events.** Build with the key and publish as usual:

   ```sh
   python3 -m rox_automation.release --config "$ROX_RELEASE_CONFIG" build \
     --source "$ROX_RELEASE_SOURCE" --sha "$ROX_RELEASE_SHA" --posthog-key "$POSTHOG_API_KEY"
   ```

   `--posthog-host` changes the region; the default is `https://us.i.posthog.com`.

Add the compose file to whatever starts the stack on boot. With
`--remove-orphans` a start without it removes the collector; the services keep
working and only log failed exports.

If nothing arrives, read `docker logs` of the collector: it logs refused
requests (a wrong key is a 401) and never logs the key.

## Turn it off

Unset `OTEL_EXPORTER_OTLP_ENDPOINT` and recreate the services, then stop the
collector. For events, unset the server key and publish a site build made
without `--posthog-key`.
