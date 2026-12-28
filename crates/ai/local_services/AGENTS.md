# local_services

The services of a RoxD installation on a person's computer: which exist, what
they need, which modules are loaded, their addresses, links and status. Driven
by `roxd local` ([`roxd/cli`](../roxd/AGENTS.md)); design, JSON format and
measurements in [`docs/design/roxd-local-install.md`](../../../docs/design/roxd-local-install.md).

- `core/` (`local_services_core`): no I/O. `catalog` is the one list of
  services and modules.
- `outbound/` (`local_services_outbound`): files under `~/.macrod` and Docker
  Compose.

## Gotchas

- `needs`, `starts_with` and `uses` in `catalog.rs` were measured by stopping
  each service. Measure again before changing one, and change the design's
  table with it.
- `starts_with` is not `needs`: the service must answer during the start only.
- The status JSON, `rox:///services` links, service and module names are read
  by other programs. Add fields; raise `schema` for anything else.
- A link never changes anything without `--confirmed`.
- Never edit the hosts file, trust a certificate or remove a volume from here.
- Every `docker compose` call names the installation's own project and passes
  `--no-deps`, or Compose starts modules the person did not choose.
- After a Wrangler update repeat a cold start without the internet
  (`WRANGLER_OFFLINE`).
- The storage mode belongs to an account, not to the computer: do not read it.
